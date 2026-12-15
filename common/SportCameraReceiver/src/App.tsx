import { convertFileSrc, invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { open } from "@tauri-apps/plugin-dialog";
import { useEffect, useMemo, useRef, useState } from "react";
import appIconUrl from "../src-tauri/icons/128x128@2x.png";
import ReceiverWorkspace, {
  formatBytes,
  formatDateTime,
  formatDuration,
  JobCard,
} from "./ReceiverWorkspace";
import type {
  DiscoveredDevice,
  MoveLocalResult,
  QrConnectedEvent,
  ReceiveJob,
  SendQueue,
  StudioCollection,
  StudioLibrary,
  StudioVideoItem,
} from "./types";

type Page = "library" | "receive";
type FilterMode = "all" | "phone" | "local" | "marked";
type ModalKind = null | "create" | "new-folder" | "workspace" | "remove-col" | "delete-folder" | "move-videos";

function Icon({ name, size = 18 }: { name: string; size?: number }) {
  const paths: Record<string, string> = {
    folder: "M3.5 7A2 2 0 0 1 5.5 5h4.2l2 2h6.8a2 2 0 0 1 2 2v8a2 2 0 0 1-2 2h-13a2 2 0 0 1-2-2z",
    folderPlus:
      "M3.5 7A2 2 0 0 1 5.5 5h4.2l2 2h6.8a2 2 0 0 1 2 2v8a2 2 0 0 1-2 2h-13a2 2 0 0 1-2-2z M12 10.5v5 M9.5 13h5",
    phone: "M8.7 2.5h6.6a2.2 2.2 0 0 1 2.2 2.2v14.6a2.2 2.2 0 0 1-2.2 2.2H8.7a2.2 2.2 0 0 1-2.2-2.2V4.7a2.2 2.2 0 0 1 2.2-2.2z M10.5 5.5h3 M12 18h.01",
    tasks: "M4.5 7h15 M4.5 12h15 M4.5 17h10",
    settings:
      "M12 9a3 3 0 1 0 0 6 3 3 0 0 0 0-6z M19.4 15a1.65 1.65 0 0 0 .33 1.82l.06.06a2 2 0 1 1-2.83 2.83l-.06-.06a1.65 1.65 0 0 0-1.82-.33 1.65 1.65 0 0 0-1 1.51V21a2 2 0 1 1-4 0v-.09a1.65 1.65 0 0 0-1-1.51 1.65 1.65 0 0 0-1.82.33l-.06.06a2 2 0 1 1-2.83-2.83l.06-.06a1.65 1.65 0 0 0 .33-1.82 1.65 1.65 0 0 0-1.51-1H3a2 2 0 1 1 0-4h.09a1.65 1.65 0 0 0 1.51-1 1.65 1.65 0 0 0-.33-1.82l-.06-.06a2 2 0 1 1 2.83-2.83l.06.06a1.65 1.65 0 0 0 1.82.33h.08a1.65 1.65 0 0 0 1-1.51V3a2 2 0 1 1 4 0v.09a1.65 1.65 0 0 0 1 1.51 1.65 1.65 0 0 0 1.82-.33l.06-.06a2 2 0 1 1 2.83 2.83l-.06.06a1.65 1.65 0 0 0-.33 1.82v.08a1.65 1.65 0 0 0 1.51 1H21a2 2 0 1 1 0 4h-.09a1.65 1.65 0 0 0-1.51 1z",
    plus: "M12 5v14 M5 12h14",
    search: "M11 4.5a6.5 6.5 0 1 0 0 13 6.5 6.5 0 0 0 0-13z M16 16l4.5 4.5",
    play: "M8 5.5 19 12 8 18.5z",
    bookmark: "M6.5 4.5A1.5 1.5 0 0 1 8 3h8a1.5 1.5 0 0 1 1.5 1.5V21L12 17.2 6.5 21z",
    list: "M4 6.5h16 M4 12h16 M4 17.5h16",
    grid: "M4 4h6.5v6.5H4z M13.5 4H20v6.5h-6.5z M4 13.5h6.5V20H4z M13.5 13.5H20V20h-6.5z",
    refresh: "M20 12a8 8 0 1 1-2.3-5.7L20 8.5 M20 4v4.5h-4.5",
    close: "M6 6l12 12 M18 6 6 18",
    external: "M14 4.5h5.5V10 M19.5 4.5 11 13 M10 6H6a1.5 1.5 0 0 0-1.5 1.5v10.5A1.5 1.5 0 0 0 6 19.5h10.5A1.5 1.5 0 0 0 18 18v-4",
    layers: "M12 3 20.5 7.5 12 12 3.5 7.5z M3.5 12 12 16.5 20.5 12 M3.5 16.5 12 21 20.5 16.5",
    trash: "M4 7h16 M9.5 4h5 M6.5 7l1 12.5a1.5 1.5 0 0 0 1.5 1.5h6a1.5 1.5 0 0 0 1.5-1.5L17.5 7 M10 11v6 M14 11v6",
  };
  return (
    <svg className="ico" style={{ width: size, height: size }} viewBox="0 0 24 24" aria-hidden="true">
      <path d={paths[name] || ""} />
    </svg>
  );
}

export default function App() {
  const [library, setLibrary] = useState<StudioLibrary | null>(null);
  const [collection, setCollection] = useState<StudioCollection | null>(null);
  const [page, setPage] = useState<Page>("library");
  const [activeFolderRel, setActiveFolderRel] = useState<string>("");
  const [filter, setFilter] = useState<FilterMode>("all");
  const [viewMode, setViewMode] = useState<"list" | "grid">("list");
  const [search, setSearch] = useState("");
  const [selectedRelPath, setSelectedRelPath] = useState<string | null>(null);
  const [previewUrl, setPreviewUrl] = useState<string | null>(null);
  const [probedMeta, setProbedMeta] = useState<{ duration: number; width: number; height: number } | null>(null);
  const [currentTime, setCurrentTime] = useState(0);

  const [jobs, setJobs] = useState<ReceiveJob[]>([]);
  const [tasksOpen, setTasksOpen] = useState(false);
  const [connectedDevice, setConnectedDevice] = useState<DiscoveredDevice | null>(null);
  const [qrRefreshSeq, setQrRefreshSeq] = useState(0);

  const [modal, setModal] = useState<ModalKind>(null);
  const [createMode, setCreateMode] = useState<"new" | "import">("new");
  const [newColName, setNewColName] = useState("");
  const [newFolderParent, setNewFolderParent] = useState("");
  const [newFolderName, setNewFolderName] = useState("");
  const [deleteDiskFiles, setDeleteDiskFiles] = useState(false);
  const [deletingFolderRel, setDeletingFolderRel] = useState<string | null>(null);
  const [confirmDeleteNonEmptyFolder, setConfirmDeleteNonEmptyFolder] = useState(false);
  const [checkedRelPaths, setCheckedRelPaths] = useState<Set<string>>(new Set());
  const [movingRelPaths, setMovingRelPaths] = useState<string[]>([]);
  const [moveTargetFolderRel, setMoveTargetFolderRel] = useState<string>("");
  const [dragOverFolderRel, setDragOverFolderRel] = useState<string | null>(null);
  const [generatedThumbs, setGeneratedThumbs] = useState<Record<string, string>>({});
  const [busy, setBusy] = useState(false);

  const [toast, setToast] = useState<{ text: string; isError?: boolean } | null>(null);
  const toastTimerRef = useRef<number | null>(null);
  const searchInputRef = useRef<HTMLInputElement>(null);
  const videoRef = useRef<HTMLVideoElement>(null);

  function showToast(text: string, isError = false) {
    setToast({ text, isError });
    if (toastTimerRef.current) window.clearTimeout(toastTimerRef.current);
    toastTimerRef.current = window.setTimeout(() => setToast(null), 3500);
  }

  async function refreshJobs() {
    try {
      const list = await invoke<ReceiveJob[]>("list_receive_jobs");
      setJobs(list);
    } catch (error) {
      showToast(String(error), true);
    }
  }

  async function handleClearCompletedJobs() {
    try {
      const list = await invoke<ReceiveJob[]>("clear_completed_receive_jobs");
      setJobs(list);
      showToast("已清理已完成传输记录");
    } catch (error) {
      showToast(String(error), true);
    }
  }

  async function loadCollectionDetail(colId: string | null, keepFolder = false) {
    if (!colId) {
      setCollection(null);
      setSelectedRelPath(null);
      return;
    }
    try {
      const detail = await invoke<StudioCollection>("get_studio_collection", { collectionId: colId });
      setCollection(detail);
      if (!keepFolder) {
        const hasRootVideos = detail.videos.some((v) => v.folderRelPath === "");
        const initialFolder = hasRootVideos || detail.folders.length === 0 ? "" : detail.receiveFolderRelPath;
        setActiveFolderRel(initialFolder);
        setFilter("all");
        setSearch("");
        setCheckedRelPaths(new Set());
        const firstInInitial = detail.videos.find((v) => v.folderRelPath === initialFolder);
        setSelectedRelPath(firstInInitial?.relPath ?? null);
      }
    } catch (error) {
      showToast(String(error), true);
    }
  }

  async function bootstrap() {
    try {
      const idx = await invoke<StudioLibrary>("get_studio_library");
      setLibrary(idx);
      const targetId = idx.activeCollectionId ?? idx.collections[0]?.id ?? null;
      await loadCollectionDetail(targetId, false);
      await refreshJobs();
    } catch (error) {
      showToast(String(error), true);
    }
  }

  useEffect(() => {
    void bootstrap();
  }, []);

  // 监听后端接收进度与扫码连接事件
  useEffect(() => {
    let unlistenJobs: (() => void) | null = null;
    let unlistenQr: (() => void) | null = null;
    let unlistenErr: (() => void) | null = null;

    listen("receive-jobs-changed", () => {
      void refreshJobs();
      if (library?.activeCollectionId) {
        void loadCollectionDetail(library.activeCollectionId, true);
      }
    }).then((fn) => {
      unlistenJobs = fn;
    });

    listen<string>("receive-storage-error", (event) => {
      showToast(event.payload, true);
    }).then((fn) => {
      unlistenErr = fn;
    });

    listen<QrConnectedEvent>("qr-phone-connected", (event) => {
      const payload = event.payload;
      setConnectedDevice(payload.device);
      setQrRefreshSeq((n) => n + 1);
      void refreshJobs();
      if (payload.autoStarted) {
        showToast(
          `${payload.device.serviceName} 已扫码信任并开始向「${payload.collectionName ?? "当前合辑"} / ${payload.folderRelPath || "根目录"}」自动传输`,
        );
      } else {
        showToast(`${payload.device.serviceName} 已通过扫码连接成功`);
      }
    }).then((fn) => {
      unlistenQr = fn;
    });

    return () => {
      unlistenJobs?.();
      unlistenQr?.();
      unlistenErr?.();
    };
  }, [library?.activeCollectionId]);

  // 全局后台自动接单与已信任手机无感重连：无论当前停在「合辑素材」还是「手机接收」页，
  // 只要已信任手机发起发送，都能在 2 秒内自动捕获并开始落盘；若手机重启换了端口则自动通过 Bonjour 刷新地址。
  useEffect(() => {
    if (!collection) return;
    const hasRunning = jobs.some((j) => j.state === "receiving");

    let cancelled = false;
    let busyTick = false;
    let consecutiveFailures = 0;

    const tick = async () => {
      if (cancelled || busyTick) return;
      busyTick = true;
      try {
        let targetDevice = connectedDevice;
        if (!targetDevice) {
          if (hasRunning) return;
          const trusted = await invoke<DiscoveredDevice[]>("discover_trusted_devices", {
            timeoutMs: 1600,
          }).catch(() => [] as DiscoveredDevice[]);
          if (cancelled || trusted.length === 0) return;
          targetDevice = trusted[0];
          setConnectedDevice(targetDevice);
        }

        try {
          const queue = await invoke<SendQueue | null>("load_send_queue", { device: targetDevice });
          consecutiveFailures = 0;
          if (cancelled || hasRunning || !queue || queue.state !== "ready") return;
          const alreadyTracked = jobs.some((j) => j.queueId === queue.queueId);
          if (alreadyTracked) return;
          const folderRel = collection.receiveFolderRelPath ?? "";
          await invoke<ReceiveJob>("start_receive", {
            device: targetDevice,
            collectionId: collection.id,
            folderRelPath: folderRel,
            queueId: queue.queueId,
            videoIds: [],
            jobId: null,
          });
          await refreshJobs();
          showToast(
            `收到手机发送清单，已自动存入「${collection.name} / ${folderRel || "根目录"}」`,
          );
        } catch {
          consecutiveFailures += 1;
          // 连续两次轮询失败（例如手机关闭服务后重开换了端口），静默通过 Bonjour 刷新已信任手机地址。
          if (consecutiveFailures >= 2) {
            consecutiveFailures = 0;
            const trusted = await invoke<DiscoveredDevice[]>("discover_trusted_devices", {
              timeoutMs: 1600,
            }).catch(() => [] as DiscoveredDevice[]);
            if (cancelled) return;
            const refreshed =
              trusted.find((d) => d.deviceId === targetDevice?.deviceId) ?? trusted[0] ?? null;
            if (refreshed && refreshed.baseUrl !== targetDevice.baseUrl) {
              setConnectedDevice(refreshed);
            }
          }
        }
      } finally {
        busyTick = false;
      }
    };

    const intervalMs = connectedDevice ? 2000 : 4500;
    const timer = window.setInterval(() => {
      void tick();
    }, intervalMs);
    if (connectedDevice) {
      void tick();
    }
    return () => {
      cancelled = true;
      window.clearInterval(timer);
    };
  }, [connectedDevice?.deviceId, connectedDevice?.baseUrl, collection?.id, collection?.receiveFolderRelPath, jobs]);

  // ⌘K 聚焦搜索框
  useEffect(() => {
    const onKeyDown = (e: KeyboardEvent) => {
      if ((e.metaKey || e.ctrlKey) && e.key.toLowerCase() === "k" && !modal) {
        e.preventDefault();
        searchInputRef.current?.focus();
      }
    };
    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  }, [modal]);

  const previewVideo: StudioVideoItem | null = useMemo(() => {
    if (!collection || !selectedRelPath) return null;
    return collection.videos.find((v) => v.relPath === selectedRelPath) ?? null;
  }, [collection, selectedRelPath]);

  // 授权并加载当前选中视频的真实本地预览地址
  useEffect(() => {
    let cancelled = false;
    setPreviewUrl(null);
    setProbedMeta(null);
    setCurrentTime(0);
    if (!collection || !previewVideo) return;
    invoke<string>("prepare_studio_preview", {
      collectionId: collection.id,
      relPath: previewVideo.relPath,
    })
      .then((absPath) => {
        if (!cancelled) setPreviewUrl(convertFileSrc(absPath));
      })
      .catch((error) => {
        if (!cancelled) showToast(`无法打开预览：${String(error)}`, true);
      });
    return () => {
      cancelled = true;
    };
  }, [collection?.id, previewVideo?.relPath]);

  // 后台按需为缺少缩略图的本地视频生成预览图并持久化缓存（并发度 3，不阻塞界面）
  useEffect(() => {
    if (!collection) return;
    let cancelled = false;
    const colId = collection.id;
    const missing = collection.videos.filter(
      (v) => !v.thumbnailUrl && !generatedThumbs[`${colId}::${v.relPath}`],
    );
    if (missing.length === 0) return;

    let cursor = 0;
    const worker = async () => {
      while (!cancelled && cursor < missing.length) {
        const current = missing[cursor];
        cursor += 1;
        try {
          const dataUrl = await invoke<string | null>("generate_video_thumbnail", {
            collectionId: colId,
            relPath: current.relPath,
          });
          if (!cancelled && dataUrl) {
            setGeneratedThumbs((prev) => ({
              ...prev,
              [`${colId}::${current.relPath}`]: dataUrl,
            }));
          }
        } catch {
          // 单个视频无法提取缩略图时保持默认播放占位，不中断队列。
        }
      }
    };

    const workers = Array.from({ length: Math.min(3, missing.length) }, () => worker());
    void Promise.all(workers);
    return () => {
      cancelled = true;
    };
  }, [collection]);

  /// 严格只返回直接位于指定目录内的视频（不包含子目录中的视频），确保分目录整理一目了然。
  function videosInFolder(folderRel: string): StudioVideoItem[] {
    if (!collection) return [];
    return collection.videos.filter((v) => v.folderRelPath === folderRel);
  }

  /// 递归统计某目录及其所有嵌套子目录内的视频数（用于删除目录前安全提示）。
  function videosInFolderTree(folderRel: string): StudioVideoItem[] {
    if (!collection) return [];
    return collection.videos.filter(
      (v) => v.folderRelPath === folderRel || v.folderRelPath.startsWith(`${folderRel}/`),
    );
  }

  const folderVideos = useMemo(
    () => videosInFolder(activeFolderRel),
    [collection, activeFolderRel],
  );

  const visibleVideos = useMemo(() => {
    const q = search.trim().toLowerCase();
    return folderVideos.filter((v) => {
      if (filter === "phone" && v.origin !== "phone") return false;
      if (filter === "local" && v.origin !== "local") return false;
      if (filter === "marked" && (v.phone?.video.markers.length ?? 0) === 0) return false;
      if (q && !v.fileName.toLowerCase().includes(q)) return false;
      return true;
    });
  }, [folderVideos, filter, search]);

  async function handleSelectCollection(colId: string) {
    if (!colId) return;
    setBusy(true);
    try {
      const idx = await invoke<StudioLibrary>("select_studio_collection", { collectionId: colId });
      setLibrary(idx);
      await loadCollectionDetail(colId, false);
    } catch (error) {
      showToast(String(error), true);
    } finally {
      setBusy(false);
    }
  }

  async function handleRemoveCollection() {
    if (!collection) return;
    const removedName = collection.name;
    const withFiles = deleteDiskFiles;
    setBusy(true);
    try {
      const idx = await invoke<StudioLibrary>("remove_studio_collection", {
        collectionId: collection.id,
        deleteFiles: withFiles,
      });
      setLibrary(idx);
      setModal(null);
      setDeleteDiskFiles(false);
      await loadCollectionDetail(idx.activeCollectionId, false);
      showToast(
        withFiles
          ? `已删除合辑「${removedName}」及磁盘文件夹`
          : `已将「${removedName}」从合辑列表移除（磁盘原文件已保留）`,
      );
    } catch (error) {
      showToast(String(error), true);
    } finally {
      setBusy(false);
    }
  }

  async function handlePickWorkspace() {
    const picked = await open({ directory: true, multiple: false, title: "选择 LeapCam 默认工作空间" });
    if (typeof picked !== "string") return;
    setBusy(true);
    try {
      const idx = await invoke<StudioLibrary>("set_studio_workspace", { path: picked });
      setLibrary(idx);
      showToast("默认工作空间已更新，已有合辑保留原位置");
    } catch (error) {
      showToast(String(error), true);
    } finally {
      setBusy(false);
    }
  }

  async function handleCreateCollection() {
    if (!library?.workspacePath) {
      showToast("请先选择默认工作空间", true);
      setModal("workspace");
      return;
    }
    setBusy(true);
    try {
      const idx = await invoke<StudioLibrary>("create_studio_collection", { name: newColName });
      setLibrary(idx);
      await loadCollectionDetail(idx.activeCollectionId, false);
      setNewColName("");
      setModal(null);
      showToast("已创建独立合辑并初始化「素材 / 成片」目录");
    } catch (error) {
      showToast(String(error), true);
    } finally {
      setBusy(false);
    }
  }

  async function handleImportExistingCollection() {
    const picked = await open({ directory: true, multiple: false, title: "选择电脑上已整理好的合辑文件夹" });
    if (typeof picked !== "string") return;
    setBusy(true);
    try {
      const idx = await invoke<StudioLibrary>("import_existing_collection", { path: picked });
      setLibrary(idx);
      await loadCollectionDetail(idx.activeCollectionId, false);
      setModal(null);
      showToast("已原地导入本地合辑并自动扫描原有目录结构");
    } catch (error) {
      showToast(String(error), true);
    } finally {
      setBusy(false);
    }
  }

  async function handleCreateFolder() {
    if (!collection) return;
    setBusy(true);
    try {
      const detail = await invoke<StudioCollection>("create_studio_folder", {
        collectionId: collection.id,
        parentRelPath: newFolderParent,
        name: newFolderName,
      });
      setCollection(detail);
      const nextRel = newFolderParent ? `${newFolderParent}/${newFolderName.trim()}` : newFolderName.trim();
      setActiveFolderRel(nextRel);
      setSelectedRelPath(null);
      setNewFolderName("");
      setModal(null);
      showToast(`已创建子目录「${nextRel}」`);
    } catch (error) {
      showToast(String(error), true);
    } finally {
      setBusy(false);
    }
  }

  async function handleDeleteFolder() {
    if (!collection || !deletingFolderRel) return;
    const targetRel = deletingFolderRel;
    setBusy(true);
    try {
      const detail = await invoke<StudioCollection>("delete_studio_folder", {
        collectionId: collection.id,
        folderRelPath: targetRel,
        deleteNonEmpty: confirmDeleteNonEmptyFolder,
      });
      setCollection(detail);
      setLibrary((prev) =>
        prev
          ? {
              ...prev,
              collections: prev.collections.map((c) =>
                c.id === detail.id ? { ...c, receiveFolderRelPath: detail.receiveFolderRelPath } : c,
              ),
            }
          : prev,
      );
      if (activeFolderRel === targetRel || activeFolderRel.startsWith(`${targetRel}/`)) {
        setActiveFolderRel("");
        setSelectedRelPath(detail.videos.find((v) => v.folderRelPath === "")?.relPath ?? null);
      }
      setDeletingFolderRel(null);
      setConfirmDeleteNonEmptyFolder(false);
      setModal(null);
      showToast(`已删除子目录「${targetRel}」`);
    } catch (error) {
      showToast(String(error), true);
    } finally {
      setBusy(false);
    }
  }

  async function handleSetReceiveFolder(folderRelPath: string) {
    if (!collection) return;
    try {
      const detail = await invoke<StudioCollection>("set_receive_folder", {
        collectionId: collection.id,
        folderRelPath,
      });
      setCollection(detail);
      setLibrary((prev) =>
        prev
          ? {
              ...prev,
              collections: prev.collections.map((c) =>
                c.id === detail.id ? { ...c, receiveFolderRelPath: detail.receiveFolderRelPath } : c,
              ),
            }
          : prev,
      );
      showToast(`已将「${folderRelPath || "合辑根目录"}」设为手机默认接收目录`);
    } catch (error) {
      showToast(String(error), true);
    }
  }

  async function handleMoveLocalVideos() {
    if (!collection) return;
    const targetFolderRel = activeFolderRel;
    const selected = await open({
      directory: false,
      multiple: true,
      title: `选择要移动到「${collection.name} / ${targetFolderRel || "根目录"}」的视频`,
      filters: [{ name: "视频文件", extensions: ["mov", "mp4", "m4v"] }],
    });
    if (!selected) return;
    const paths = typeof selected === "string" ? [selected] : selected;
    if (paths.length === 0) return;

    setBusy(true);
    try {
      const res = await invoke<MoveLocalResult>("move_local_videos_to_collection", {
        collectionId: collection.id,
        targetFolderRelPath: targetFolderRel,
        paths,
      });
      setCollection(res.detail);
      if (targetFolderRel) setActiveFolderRel(targetFolderRel);
      if (res.firstRelPath) setSelectedRelPath(res.firstRelPath);
      showToast(`已将 ${res.movedCount} 段本地视频移动到「${targetFolderRel || "根目录"}」`);
    } catch (error) {
      showToast(String(error), true);
    } finally {
      setBusy(false);
    }
  }

  async function handleMoveVideoFolder(sourceRelPath: string, targetFolderRelPath: string) {
    if (!collection) return;
    setBusy(true);
    try {
      const detail = await invoke<StudioCollection>("move_studio_file", {
        collectionId: collection.id,
        sourceRelPath,
        targetFolderRelPath,
      });
      setCollection(detail);
      const fileName = sourceRelPath.split("/").pop() || "";
      const nextRel = targetFolderRelPath ? `${targetFolderRelPath}/${fileName}` : fileName;
      setSelectedRelPath(nextRel);
      setCheckedRelPaths((prev) => {
        if (!prev.has(sourceRelPath)) return prev;
        const next = new Set(prev);
        next.delete(sourceRelPath);
        return next;
      });
      showToast(`已将文件移动到「${targetFolderRelPath || "合辑根目录"}」`);
    } catch (error) {
      showToast(String(error), true);
    } finally {
      setBusy(false);
    }
  }

  async function handleMoveVideosBatch(relPaths: string[], targetFolderRelPath: string) {
    if (!collection || relPaths.length === 0) return;
    setBusy(true);
    try {
      const res = await invoke<{ detail: StudioCollection; movedCount: number }>("move_studio_files", {
        collectionId: collection.id,
        sourceRelPaths: relPaths,
        targetFolderRelPath,
      });
      setCollection(res.detail);
      setCheckedRelPaths(new Set());
      setMovingRelPaths([]);
      setModal(null);
      if (res.movedCount === 0) {
        showToast("所选视频已在目标目录中");
      } else {
        showToast(`已将 ${res.movedCount} 段视频移动到「${targetFolderRelPath || "合辑根目录"}」`);
      }
    } catch (error) {
      showToast(String(error), true);
    } finally {
      setBusy(false);
    }
  }

  function toggleChecked(relPath: string) {
    setCheckedRelPaths((prev) => {
      const next = new Set(prev);
      if (next.has(relPath)) next.delete(relPath);
      else next.add(relPath);
      return next;
    });
  }

  function openMoveVideosModal(relPaths: string[]) {
    if (!collection || relPaths.length === 0) return;
    const firstParent = relPaths[0].includes("/") ? relPaths[0].slice(0, relPaths[0].lastIndexOf("/")) : "";
    const suggested = collection.folders.find((f) => f.relPath !== firstParent)?.relPath ?? "";
    setMovingRelPaths(relPaths);
    setMoveTargetFolderRel(suggested);
    setModal("move-videos");
  }

  function startVideoDrag(e: React.DragEvent, relPath: string) {
    const batch = checkedRelPaths.has(relPath) ? Array.from(checkedRelPaths) : [relPath];
    e.dataTransfer.setData("application/x-leapcam-videos", JSON.stringify(batch));
    e.dataTransfer.effectAllowed = "move";
  }

  function handleFolderDrop(e: React.DragEvent, targetFolderRelPath: string) {
    e.preventDefault();
    setDragOverFolderRel(null);
    const raw = e.dataTransfer.getData("application/x-leapcam-videos");
    if (!raw) return;
    try {
      const paths = JSON.parse(raw) as string[];
      if (Array.isArray(paths) && paths.length > 0) {
        void handleMoveVideosBatch(paths, targetFolderRelPath);
      }
    } catch {
      // 忽略无效拖拽数据
    }
  }

  async function handleReveal(relPath?: string) {
    if (!collection) return;
    try {
      await invoke("reveal_studio_path", {
        collectionId: collection.id,
        relPath: relPath ?? null,
      });
    } catch (error) {
      showToast(String(error), true);
    }
  }

  function jumpToMarker(sec: number) {
    const el = videoRef.current;
    if (!el) return;
    el.currentTime = sec;
    void el.play().catch(() => {});
  }

  const activeJobCount = jobs.filter((j) => j.state === "receiving").length;
  const totalSize = (collection?.videos ?? []).reduce((sum, v) => sum + v.fileSize, 0);
  const folderSize = folderVideos.reduce((sum, v) => sum + v.fileSize, 0);
  const markedCount = (collection?.videos ?? []).filter((v) => (v.phone?.video.markers.length ?? 0) > 0).length;
  const activeDuration = previewVideo?.duration ?? probedMeta?.duration ?? 0;
  const activeMarkers = previewVideo?.phone?.video.markers ?? [];

  return (
    <div className="studio-shell">
      {/* 左侧精简导航栏 */}
      <aside className="rail">
        <button
          className="brand-mark"
          title="LeapCam Studio（返回合辑素材）"
          onClick={() => setPage("library")}
        >
          <img src={appIconUrl} alt="LeapCam" />
        </button>

        <nav className="rail-nav" aria-label="核心工作区">
          <button
            className={`rail-btn ${page === "library" ? "active" : ""}`}
            onClick={() => setPage("library")}
          >
            <Icon name="folder" size={20} />
            <span>合辑素材</span>
          </button>
          <button
            className={`rail-btn ${page === "receive" ? "active" : ""}`}
            onClick={() => setPage("receive")}
          >
            {activeJobCount > 0 && <span className="rail-dot" />}
            <Icon name="phone" size={20} />
            <span>手机接收</span>
          </button>
        </nav>

        <nav className="rail-nav bottom" aria-label="任务与设置">
          <button
            className={`rail-btn ${tasksOpen ? "active" : ""}`}
            onClick={() => setTasksOpen((v) => !v)}
          >
            {activeJobCount > 0 && <span className="rail-count">{activeJobCount}</span>}
            <Icon name="tasks" size={19} />
            <span>任务</span>
          </button>
          <button className="rail-btn" onClick={() => setModal("workspace")}>
            <Icon name="settings" size={19} />
            <span>设置</span>
          </button>
        </nav>
      </aside>

      {/* 右侧主画布 */}
      <div className="frame">
        <header className="topbar">
          <div className="col-picker">
            <span className="col-badge">
              {collection ? collection.name.slice(0, 2) : <Icon name="folder" size={15} />}
            </span>
            <select
              aria-label="切换合辑"
              value={collection?.id ?? ""}
              disabled={!library?.collections.length || busy}
              onChange={(e) => void handleSelectCollection(e.target.value)}
            >
              {!library?.collections.length ? (
                <option value="">尚未创建合辑</option>
              ) : (
                library.collections.map((c) => (
                  <option value={c.id} key={c.id}>
                    {c.name}
                  </option>
                ))
              )}
            </select>
            <button
              className="icon-sq"
              style={{ width: 27, height: 27 }}
              title="新建或导入合辑"
              onClick={() => {
                setCreateMode("new");
                setNewColName("");
                setModal("create");
              }}
            >
              <Icon name="plus" size={14} />
            </button>
            {collection && (
              <button
                className="icon-sq"
                style={{ width: 27, height: 27 }}
                title="移除或删除当前合辑"
                disabled={busy}
                onClick={() => {
                  setDeleteDiskFiles(false);
                  setModal("remove-col");
                }}
              >
                <Icon name="trash" size={14} />
              </button>
            )}
          </div>

          <label className="search-box">
            <Icon name="search" size={15} />
            <input
              ref={searchInputRef}
              value={search}
              onChange={(e) => setSearch(e.target.value)}
              placeholder="搜索当前目录视频文件名…"
              disabled={page !== "library" || !collection}
            />
            <kbd>⌘K</kbd>
          </label>

          <span className="local-pill">
            <i />
            原片仅存本机
          </span>
        </header>

        {page === "library" ? (
          !collection ? (
            <main className="workspace-pad">
              <section className="onboarding">
                <div className="onboarding-ico">
                  <Icon name="folder" size={34} />
                </div>
                <span className="badge-chip mint">LeapCam Studio</span>
                <h1>本地素材，按场次与机位井然有序。</h1>
                <p>
                  选择一个本地文件夹作为工作空间，按场次新建合辑，或直接原地导入电脑上已经整理好的比赛素材目录。
                </p>
                <div style={{ display: "flex", gap: 10, marginTop: 8, flexWrap: "wrap", justifyContent: "center" }}>
                  <button
                    className="btn primary"
                    onClick={() => {
                      setCreateMode("new");
                      setModal(library?.workspacePath ? "create" : "workspace");
                    }}
                  >
                    <Icon name="plus" size={16} /> 新建合辑
                  </button>
                  <button
                    className="btn"
                    onClick={() => void handleImportExistingCollection()}
                  >
                    <Icon name="folder" size={15} /> 导入已有合辑
                  </button>
                  <button className="btn subtle" onClick={() => setModal("workspace")}>
                    更改工作空间
                  </button>
                </div>
                {library?.workspacePath && (
                  <small className="muted mono" style={{ fontSize: 11, marginTop: 6 }}>
                    默认工作空间：{library.workspacePath}
                  </small>
                )}
              </section>
            </main>
          ) : (
            <div className={`organizer-shell ${previewVideo ? "has-preview" : ""}`}>
              {/* 左栏：当前合辑专属多级文件夹目录树 */}
              <aside className="folder-sidebar" aria-label="合辑目录结构">
                <div className="folder-side-head">
                  <span>合辑目录</span>
                  <button
                    className="icon-sq"
                    style={{ width: 26, height: 26 }}
                    title="新建子文件夹"
                    onClick={() => {
                      setNewFolderParent(activeFolderRel);
                      setNewFolderName("");
                      setModal("new-folder");
                    }}
                  >
                    <Icon name="folderPlus" size={14} />
                  </button>
                </div>

                <div className="tree-list">
                  <button
                    className={`tree-item ${activeFolderRel === "" ? "active" : ""} ${dragOverFolderRel === "" ? "drop-target" : ""}`}
                    onDragOver={(e) => {
                      e.preventDefault();
                      e.dataTransfer.dropEffect = "move";
                      if (dragOverFolderRel !== "") setDragOverFolderRel("");
                    }}
                    onDragLeave={() => {
                      if (dragOverFolderRel === "") setDragOverFolderRel(null);
                    }}
                    onDrop={(e) => handleFolderDrop(e, "")}
                    onClick={() => {
                      setActiveFolderRel("");
                      setCheckedRelPaths(new Set());
                      setSelectedRelPath(videosInFolder("")[0]?.relPath ?? null);
                    }}
                  >
                    <Icon name="layers" size={15} />
                    <span className="tree-name">根目录</span>
                    {collection.receiveFolderRelPath === "" && <span className="tree-recv-tag">接收</span>}
                    <span className="tree-cnt">{videosInFolder("").length}</span>
                  </button>

                  {collection.folders.map((folder) => {
                    const cnt = videosInFolder(folder.relPath).length;
                    const isRecv = collection.receiveFolderRelPath === folder.relPath;
                    const isActive = activeFolderRel === folder.relPath;
                    const isDrop = dragOverFolderRel === folder.relPath;
                    return (
                      <div key={folder.relPath} className={`tree-row ${isActive ? "is-active" : ""}`}>
                        <button
                          className={`tree-item ${isActive ? "active" : ""} ${isDrop ? "drop-target" : ""}`}
                          style={{ paddingLeft: `${10 + folder.depth * 14}px` }}
                          onDragOver={(e) => {
                            e.preventDefault();
                            e.dataTransfer.dropEffect = "move";
                            if (dragOverFolderRel !== folder.relPath) setDragOverFolderRel(folder.relPath);
                          }}
                          onDragLeave={() => {
                            if (dragOverFolderRel === folder.relPath) setDragOverFolderRel(null);
                          }}
                          onDrop={(e) => handleFolderDrop(e, folder.relPath)}
                          onClick={() => {
                            setActiveFolderRel(folder.relPath);
                            setCheckedRelPaths(new Set());
                            const first = videosInFolder(folder.relPath)[0];
                            setSelectedRelPath(first?.relPath ?? null);
                          }}
                        >
                          <Icon name="folder" size={14} />
                          <span className="tree-name" title={folder.relPath}>
                            {folder.name}
                          </span>
                          {isRecv && <span className="tree-recv-tag">接收</span>}
                          <span className="tree-cnt">{cnt}</span>
                        </button>
                        <button
                          type="button"
                          className="tree-del"
                          title={`删除子目录「${folder.relPath}」`}
                          onClick={(e) => {
                            e.stopPropagation();
                            setDeletingFolderRel(folder.relPath);
                            setConfirmDeleteNonEmptyFolder(false);
                            setModal("delete-folder");
                          }}
                        >
                          <Icon name="trash" size={13} />
                        </button>
                      </div>
                    );
                  })}
                </div>

                <div className="folder-side-foot">
                  <div className="stat-line">
                    <span>合辑总视频</span>
                    <b>{collection.videos.length} 段</b>
                  </div>
                  <div className="stat-line">
                    <span>合辑总大小</span>
                    <b>{formatBytes(totalSize)}</b>
                  </div>
                  <div className="stat-line">
                    <span>含精彩标记</span>
                    <b className={markedCount ? "amber" : ""}>{markedCount} 段</b>
                  </div>
                  <small className="muted" style={{ fontSize: 10.5, lineHeight: 1.45 }}>
                    与磁盘真实文件夹自动同步；可直接把视频拖到左侧目录移动。
                  </small>
                </div>
              </aside>

              {/* 中栏：素材列表 / 网格主区 */}
              <main className="media-center">
                <div className="breadcrumb-bar">
                  <div className="breadcrumb-left">
                    <div className="breadcrumb-path">
                      <span>{collection.name}</span>
                      <span className="sep">/</span>
                      <span className="mint">{activeFolderRel || "根目录"}</span>
                    </div>
                    <div className="breadcrumb-sub">
                      <span>
                        {folderVideos.length} 段视频 · {formatBytes(folderSize)}
                      </span>
                      {collection.receiveFolderRelPath === activeFolderRel && (
                        <span className="badge-chip mint">当前手机默认接收目录</span>
                      )}
                    </div>
                  </div>

                  <div className="breadcrumb-actions">
                    {collection.receiveFolderRelPath !== activeFolderRel && (
                      <button
                        className="btn subtle sm"
                        onClick={() => void handleSetReceiveFolder(activeFolderRel)}
                      >
                        设为手机接收目录
                      </button>
                    )}
                    <button className="btn" disabled={busy} onClick={() => void handleMoveLocalVideos()}>
                      <Icon name="plus" size={14} /> 移入本地视频
                    </button>
                  </div>
                </div>

                <section className="panel-card">
                  <div className="panel-toolbar">
                    <div className="filter-pills">
                      {(
                        [
                          ["all", "全部"],
                          ["phone", "手机接收"],
                          ["local", "本地放入"],
                          ["marked", "含精彩标记"],
                        ] as const
                      ).map(([k, label]) => (
                        <button
                          key={k}
                          className={filter === k ? "active" : ""}
                          onClick={() => setFilter(k)}
                        >
                          {label}
                        </button>
                      ))}
                    </div>
                    <div style={{ display: "flex", alignItems: "center", gap: 8 }}>
                      <div className="view-switch">
                        <button
                          className={viewMode === "list" ? "active" : ""}
                          title="列表视图"
                          onClick={() => setViewMode("list")}
                        >
                          <Icon name="list" size={15} />
                        </button>
                        <button
                          className={viewMode === "grid" ? "active" : ""}
                          title="网格视图"
                          onClick={() => setViewMode("grid")}
                        >
                          <Icon name="grid" size={15} />
                        </button>
                      </div>
                      <button
                        className="icon-sq"
                        style={{ width: 28, height: 28 }}
                        title="重新扫描磁盘目录"
                        onClick={() => {
                          void loadCollectionDetail(collection.id, true);
                          showToast("已重新扫描当前合辑磁盘目录");
                        }}
                      >
                        <Icon name="refresh" size={14} />
                      </button>
                    </div>
                  </div>

                  {checkedRelPaths.size > 0 && (
                    <div className="batch-bar">
                      <span>
                        已选 <b className="mint">{checkedRelPaths.size}</b> 段视频（也可直接拖到左侧任意子目录）
                      </span>
                      <div style={{ display: "flex", gap: 8 }}>
                        <button
                          className="btn primary sm"
                          disabled={busy}
                          onClick={() => openMoveVideosModal(Array.from(checkedRelPaths))}
                        >
                          移动到目录…
                        </button>
                        <button className="btn subtle sm" onClick={() => setCheckedRelPaths(new Set())}>
                          取消选择
                        </button>
                      </div>
                    </div>
                  )}

                  {visibleVideos.length === 0 ? (
                    <div style={{ padding: "56px 20px", textAlign: "center" }} className="muted">
                      <b style={{ display: "block", color: "var(--text-primary)", marginBottom: 6 }}>
                        当前文件夹暂无匹配视频
                      </b>
                      <small>
                        可点击右上角「移入本地视频」将其他位置的文件移入此目录，或从左侧「手机接收」直接传入。
                      </small>
                    </div>
                  ) : viewMode === "list" ? (
                    visibleVideos.map((v) => {
                      const markersCount = v.phone?.video.markers.length ?? 0;
                      const thumb = v.thumbnailUrl ?? generatedThumbs[`${collection.id}::${v.relPath}`] ?? null;
                      const isChecked = checkedRelPaths.has(v.relPath);
                      return (
                        <article
                          key={v.relPath}
                          draggable
                          onDragStart={(e) => startVideoDrag(e, v.relPath)}
                          className={`source-row ${selectedRelPath === v.relPath ? "selected" : ""}`}
                          onClick={() => setSelectedRelPath(v.relPath)}
                        >
                          <button
                            type="button"
                            className={`row-check ${isChecked ? "checked" : ""}`}
                            title={isChecked ? "取消勾选" : "勾选用于批量移动"}
                            onClick={(e) => {
                              e.stopPropagation();
                              toggleChecked(v.relPath);
                            }}
                          >
                            ✓
                          </button>
                          <div className="thumb-box">
                            {thumb ? (
                              <img src={thumb} alt={v.fileName} />
                            ) : (
                              <Icon name="play" size={17} />
                            )}
                            {v.duration != null && <span className="dur">{formatDuration(v.duration)}</span>}
                          </div>
                          <div className="source-meta">
                            <b title={v.fileName}>{v.fileName}</b>
                            <div className="line2">
                              {v.width && v.height && (
                                <span>
                                  {v.width}×{v.height}
                                  {v.fps ? ` · ${Math.round(v.fps)}fps` : ""}
                                </span>
                              )}
                              <span className={`badge-chip ${v.origin === "phone" ? "mint" : ""}`}>
                                {v.origin === "phone" ? "手机接收" : "本地放入"}
                              </span>
                              {markersCount > 0 && (
                                <span className="badge-chip amber">
                                  <Icon name="bookmark" size={11} /> {markersCount} 标记
                                </span>
                              )}
                            </div>
                          </div>
                          <div className="mono muted" style={{ fontSize: 11.5 }}>
                            {formatBytes(v.fileSize)}
                          </div>
                          <div style={{ display: "flex", gap: 6 }} onClick={(e) => e.stopPropagation()}>
                            <button
                              className="btn subtle sm"
                              disabled={busy}
                              onClick={() => openMoveVideosModal([v.relPath])}
                            >
                              移动
                            </button>
                            <button className="btn subtle sm" onClick={() => void handleReveal(v.relPath)}>
                              定位
                            </button>
                          </div>
                        </article>
                      );
                    })
                  ) : (
                    <div className="source-grid">
                      {visibleVideos.map((v) => {
                        const markersCount = v.phone?.video.markers.length ?? 0;
                        const thumb = v.thumbnailUrl ?? generatedThumbs[`${collection.id}::${v.relPath}`] ?? null;
                        const isChecked = checkedRelPaths.has(v.relPath);
                        return (
                          <article
                            key={v.relPath}
                            draggable
                            onDragStart={(e) => startVideoDrag(e, v.relPath)}
                            className={`source-card ${selectedRelPath === v.relPath ? "selected" : ""}`}
                            onClick={() => setSelectedRelPath(v.relPath)}
                          >
                            <div className="card-thumb">
                              {thumb ? (
                                <img src={thumb} alt={v.fileName} />
                              ) : (
                                <Icon name="play" size={22} />
                              )}
                              <div className="top-badge">
                                {markersCount > 0 && (
                                  <span className="badge-chip amber">
                                    <Icon name="bookmark" size={11} /> {markersCount}
                                  </span>
                                )}
                              </div>
                              <button
                                type="button"
                                className={`card-check ${isChecked ? "checked" : ""}`}
                                title={isChecked ? "取消勾选" : "勾选用于批量移动"}
                                onClick={(e) => {
                                  e.stopPropagation();
                                  toggleChecked(v.relPath);
                                }}
                              >
                                ✓
                              </button>
                              {v.duration != null && (
                                <span className="dur">{formatDuration(v.duration)}</span>
                              )}
                            </div>
                            <div className="card-body">
                              <b title={v.fileName}>{v.fileName}</b>
                              <div className="card-foot">
                                <span>{formatBytes(v.fileSize)}</span>
                                <span className={v.origin === "phone" ? "mint" : "muted"}>
                                  {v.origin === "phone" ? "手机接收" : "本地放入"}
                                </span>
                              </div>
                            </div>
                          </article>
                        );
                      })}
                    </div>
                  )}
                </section>
              </main>

              {/* 右栏：轻量原片预览与手机标记检视栏 */}
              {previewVideo && (
                <aside className="preview-inspector" aria-label="原片预览与标记详情">
                  <div className="inspector-head">
                    <b>原片预览与标记</b>
                    <button
                      className="icon-sq"
                      style={{ width: 28, height: 28 }}
                      title="关闭预览"
                      onClick={() => setSelectedRelPath(null)}
                    >
                      <Icon name="close" size={14} />
                    </button>
                  </div>

                  <div className="desktop-player">
                    {previewUrl ? (
                      <video
                        key={previewUrl}
                        ref={videoRef}
                        src={`${previewUrl}#t=0.001`}
                        poster={
                          previewVideo.thumbnailUrl ??
                          generatedThumbs[`${collection.id}::${previewVideo.relPath}`] ??
                          undefined
                        }
                        controls
                        playsInline
                        preload="auto"
                        onLoadedMetadata={(e) => {
                          const el = e.currentTarget;
                          if (Number.isFinite(el.duration) && el.duration > 0) {
                            setProbedMeta({
                              duration: el.duration,
                              width: el.videoWidth,
                              height: el.videoHeight,
                            });
                          }
                        }}
                        onTimeUpdate={(e) => setCurrentTime(e.currentTarget.currentTime)}
                      />
                    ) : (
                      <div style={{ aspectRatio: "16/9", display: "grid", placeItems: "center" }} className="muted">
                        加载预览…
                      </div>
                    )}

                    {activeMarkers.length > 0 && activeDuration > 0 && (
                      <div className="marker-bar">
                        <div className="timeline-track">
                          <div
                            className="timeline-fill"
                            style={{ width: `${Math.min(100, (currentTime / activeDuration) * 100)}%` }}
                          />
                          {activeMarkers.map((m) => (
                            <button
                              key={m.id}
                              type="button"
                              className="timeline-marker-dot"
                              title={`跳转到 ${formatDuration(m.offset)}`}
                              style={{ left: `${Math.min(98, (m.offset / activeDuration) * 100)}%` }}
                              onClick={() => jumpToMarker(m.offset)}
                            />
                          ))}
                        </div>
                      </div>
                    )}
                  </div>

                  <div>
                    <div style={{ fontSize: 11.5, color: "var(--text-secondary)", marginBottom: 7 }}>
                      手机拍摄精彩标记 {activeMarkers.length ? "（点击精准跳转）" : ""}
                    </div>
                    {activeMarkers.length > 0 ? (
                      <div className="marker-list">
                        {activeMarkers.map((m, idx) => (
                          <button
                            key={m.id}
                            className="marker-jump"
                            onClick={() => jumpToMarker(m.offset)}
                          >
                            <Icon name="bookmark" size={12} /> #{idx + 1} · {formatDuration(m.offset)}
                          </button>
                        ))}
                      </div>
                    ) : (
                      <div className="muted" style={{ fontSize: 12 }}>
                        此视频未添加精彩标记。
                      </div>
                    )}
                  </div>

                  <div className="move-folder-box">
                    <span className="muted">所在子目录</span>
                    <select
                      value={previewVideo.folderRelPath}
                      disabled={busy}
                      onChange={(e) => void handleMoveVideoFolder(previewVideo.relPath, e.target.value)}
                    >
                      <option value="">合辑根目录</option>
                      {collection.folders.map((f) => (
                        <option value={f.relPath} key={f.relPath}>
                          {f.relPath}
                        </option>
                      ))}
                    </select>
                  </div>

                  <div className="meta-kv">
                    <div>
                      <span>文件名</span>
                      <b title={previewVideo.fileName}>{previewVideo.fileName}</b>
                    </div>
                    <div>
                      <span>画幅 / 时长</span>
                      <b>
                        {previewVideo.width ?? probedMeta?.width
                          ? `${previewVideo.width ?? probedMeta?.width}×${previewVideo.height ?? probedMeta?.height}`
                          : "—"}
                        {activeDuration > 0 ? ` · ${formatDuration(activeDuration)}` : ""}
                      </b>
                    </div>
                    <div>
                      <span>拍摄 / 修改</span>
                      <b>{formatDateTime(previewVideo.phone?.video.createdAt ?? previewVideo.modifiedAt)}</b>
                    </div>
                    <div>
                      <span>来源</span>
                      <b>
                        {previewVideo.origin === "phone"
                          ? `手机无线接收（${previewVideo.phone?.deviceName || "iPhone"}）`
                          : "合辑目录自动扫描"}
                      </b>
                    </div>
                    <div>
                      <span>磁盘路径</span>
                      <b className="mono" style={{ fontSize: 10.5, color: "var(--text-secondary)" }} title={previewVideo.path}>
                        {previewVideo.relPath}
                      </b>
                    </div>
                  </div>

                  <div style={{ display: "grid", gap: 8, marginTop: "auto" }}>
                    <button className="btn primary" onClick={() => void handleReveal(previewVideo.relPath)}>
                      <Icon name="external" size={15} /> 在 Finder 中显示
                    </button>
                  </div>
                </aside>
              )}
            </div>
          )
        ) : (
          <ReceiverWorkspace
            collections={library?.collections ?? []}
            collection={collection}
            connectedDevice={connectedDevice}
            jobs={jobs}
            qrRefreshSeq={qrRefreshSeq}
            onConnectedDeviceChange={setConnectedDevice}
            onSelectCollection={handleSelectCollection}
            onSelectReceiveFolder={handleSetReceiveFolder}
            onJobsChanged={refreshJobs}
            onClearCompletedJobs={handleClearCompletedJobs}
            onCollectionChanged={() => loadCollectionDetail(collection?.id ?? null, true)}
            onToast={showToast}
          />
        )}
      </div>

      {/* 全局传输任务抽屉 */}
      {tasksOpen && (
        <aside className="task-drawer" aria-label="传输任务中心">
          <div style={{ display: "flex", justifyContent: "space-between", alignItems: "center", gap: 8 }}>
            <b style={{ fontSize: 15 }}>传输任务</b>
            <div style={{ display: "flex", alignItems: "center", gap: 6 }}>
              {jobs.some((j) => j.state === "completed") && (
                <button className="btn subtle sm" onClick={() => void handleClearCompletedJobs()}>
                  清理已完成
                </button>
              )}
              <button className="icon-sq" style={{ width: 28, height: 28 }} onClick={() => setTasksOpen(false)}>
                <Icon name="close" size={14} />
              </button>
            </div>
          </div>
          {jobs.length > 0 ? (
            jobs.map((j) => (
              <JobCard
                key={j.id}
                job={j}
                compact
                onStop={(id) => void invoke("stop_receive", { jobId: id })}
                onResume={(jb) =>
                  void invoke("start_receive", {
                    device: connectedDevice ?? jb.device,
                    collectionId: jb.collection.id,
                    folderRelPath: jb.folderRelPath,
                    queueId: jb.queueId,
                    videoIds: [],
                    jobId: jb.id,
                  })
                    .then(() => refreshJobs())
                    .catch((e) => showToast(String(e), true))
                }
              />
            ))
          ) : (
            <div className="muted" style={{ fontSize: 12.5, padding: "16px 0" }}>
              暂无传输任务。
            </div>
          )}
          <small className="muted" style={{ fontSize: 11, lineHeight: 1.5 }}>
            接收任务固定绑定确认时的合辑与子目录；切换页面不会影响进行中的传输。
          </small>
        </aside>
      )}

      {/* 弹窗：新建/导入合辑、新建子文件夹、工作空间设置 */}
      {modal && (
        <div className="modal-mask" onClick={() => setModal(null)}>
          <div className="modal-box" onClick={(e) => e.stopPropagation()}>
            <header>
              <h2>
                {modal === "create"
                  ? "新建 / 导入合辑"
                  : modal === "new-folder"
                    ? "新建合辑子文件夹"
                    : modal === "remove-col"
                      ? "移除合辑"
                      : modal === "delete-folder"
                        ? "删除子文件夹"
                        : modal === "move-videos"
                          ? `移动 ${movingRelPaths.length} 段视频`
                          : "工作空间设置"}
              </h2>
              <button className="icon-sq" style={{ width: 30, height: 30 }} onClick={() => setModal(null)}>
                <Icon name="close" size={15} />
              </button>
            </header>

            {modal === "create" && (
              <>
                <div className="modal-tabs" role="tablist">
                  <button
                    type="button"
                    className={createMode === "new" ? "active" : ""}
                    onClick={() => setCreateMode("new")}
                  >
                    新建空白合辑
                  </button>
                  <button
                    type="button"
                    className={createMode === "import" ? "active" : ""}
                    onClick={() => setCreateMode("import")}
                  >
                    导入已有文件夹
                  </button>
                </div>

                {createMode === "new" ? (
                  <>
                    <label>
                      合辑名称
                      <input
                        value={newColName}
                        onChange={(e) => setNewColName(e.target.value)}
                        placeholder="例如：周末联赛 · 第二场"
                        autoFocus
                      />
                    </label>
                    <div className="dir-preview">
                      <span>在默认工作空间新建目录</span>
                      <strong>
                        {library?.workspacePath
                          ? `${library.workspacePath}/${newColName.trim() || "合辑名称"}/{素材, 成片}`
                          : "尚未设置工作空间，请先在设置中选择目录"}
                      </strong>
                    </div>
                    <footer>
                      <button className="btn subtle" onClick={() => setModal(null)}>
                        取消
                      </button>
                      <button
                        className="btn primary"
                        disabled={busy || !newColName.trim()}
                        onClick={() => void handleCreateCollection()}
                      >
                        创建合辑
                      </button>
                    </footer>
                  </>
                ) : (
                  <>
                    <p className="muted" style={{ margin: 0, fontSize: 12.5, lineHeight: 1.6 }}>
                      直接选择电脑上已整理好的文件夹作为独立合辑：<b>原地纳管，不复制、不移动原文件、完整保留你原有的子目录结构</b>，并自动扫描其中的视频。
                    </p>
                    <footer>
                      <button className="btn subtle" onClick={() => setModal(null)}>
                        取消
                      </button>
                      <button
                        className="btn primary"
                        disabled={busy}
                        onClick={() => void handleImportExistingCollection()}
                      >
                        <Icon name="folder" size={15} /> 选择本地文件夹并导入
                      </button>
                    </footer>
                  </>
                )}
              </>
            )}

            {modal === "new-folder" && collection && (
              <>
                <label>
                  上级目录
                  <select value={newFolderParent} onChange={(e) => setNewFolderParent(e.target.value)}>
                    <option value="">合辑根目录</option>
                    {collection.folders.map((f) => (
                      <option value={f.relPath} key={f.relPath}>
                        {f.relPath}
                      </option>
                    ))}
                  </select>
                </label>
                <label>
                  文件夹名称
                  <input
                    value={newFolderName}
                    onChange={(e) => setNewFolderName(e.target.value)}
                    placeholder="例如：机位1（iPhone主位）"
                    autoFocus
                  />
                </label>
                <div className="dir-preview">
                  <span>对应磁盘路径</span>
                  <strong>
                    {collection.path}/{newFolderParent ? `${newFolderParent}/` : ""}
                    {newFolderName.trim() || "文件夹名称"}
                  </strong>
                </div>
                <footer>
                  <button className="btn subtle" onClick={() => setModal(null)}>
                    取消
                  </button>
                  <button
                    className="btn primary"
                    disabled={busy || !newFolderName.trim()}
                    onClick={() => void handleCreateFolder()}
                  >
                    创建文件夹
                  </button>
                </footer>
              </>
            )}

            {modal === "remove-col" && collection && (
              <>
                <p className="muted" style={{ margin: 0, fontSize: 13, lineHeight: 1.6 }}>
                  默认仅将 <b>「{collection.name}」</b> 从合辑列表中移除，<b>不会删除</b>硬盘上的文件夹和原视频。
                </p>
                <div className="dir-preview">
                  <span>磁盘目录位置</span>
                  <strong>{collection.path}</strong>
                </div>
                <label
                  style={{
                    display: "flex",
                    alignItems: "center",
                    gap: 9,
                    padding: "10px 12px",
                    borderRadius: 10,
                    background: deleteDiskFiles ? "var(--red-soft)" : "var(--bg-canvas)",
                    border: `1px solid ${deleteDiskFiles ? "rgba(255, 69, 58, 0.55)" : "var(--border-subtle)"}`,
                    color: deleteDiskFiles ? "#ff6961" : "var(--text-secondary)",
                    cursor: "pointer",
                  }}
                >
                  <input
                    type="checkbox"
                    checked={deleteDiskFiles}
                    onChange={(e) => setDeleteDiskFiles(e.target.checked)}
                    style={{ width: 16, height: 16, margin: 0 }}
                  />
                  <span>同时永久删除磁盘上的整个文件夹及全部视频（不可恢复）</span>
                </label>
                <footer>
                  <button className="btn subtle" onClick={() => setModal(null)}>
                    取消
                  </button>
                  <button
                    className={`btn ${deleteDiskFiles ? "danger-outline" : "primary"}`}
                    disabled={busy}
                    onClick={() => void handleRemoveCollection()}
                  >
                    {deleteDiskFiles ? "确认永久删除合辑与视频" : "仅从列表移除（保留原文件）"}
                  </button>
                </footer>
              </>
            )}

            {modal === "delete-folder" && collection && deletingFolderRel && (() => {
              const insideCount = videosInFolderTree(deletingFolderRel).length;
              return (
                <>
                  <p className="muted" style={{ margin: 0, fontSize: 13, lineHeight: 1.6 }}>
                    {insideCount === 0 ? (
                      <>
                        确定要删除空文件夹 <b>「{deletingFolderRel}」</b> 吗？
                      </>
                    ) : (
                      <>
                        文件夹 <b>「{deletingFolderRel}」</b>（含其子目录）中仍有{" "}
                        <b className="amber">{insideCount} 段视频</b>。建议先移走视频，或勾选下方确认项连同视频一并删除。
                      </>
                    )}
                  </p>
                  <div className="dir-preview">
                    <span>对应磁盘路径</span>
                    <strong>{collection.path}/{deletingFolderRel}</strong>
                  </div>
                  {insideCount > 0 && (
                    <label
                      style={{
                        display: "flex",
                        alignItems: "center",
                        gap: 9,
                        padding: "10px 12px",
                        borderRadius: 10,
                        background: confirmDeleteNonEmptyFolder ? "var(--red-soft)" : "var(--bg-canvas)",
                        border: `1px solid ${confirmDeleteNonEmptyFolder ? "rgba(255, 69, 58, 0.55)" : "var(--border-subtle)"}`,
                        color: confirmDeleteNonEmptyFolder ? "#ff6961" : "var(--text-secondary)",
                        cursor: "pointer",
                      }}
                    >
                      <input
                        type="checkbox"
                        checked={confirmDeleteNonEmptyFolder}
                        onChange={(e) => setConfirmDeleteNonEmptyFolder(e.target.checked)}
                        style={{ width: 16, height: 16, margin: 0 }}
                      />
                      <span>我确认同时永久删除其中的 {insideCount} 段视频（不可恢复）</span>
                    </label>
                  )}
                  <footer>
                    <button className="btn subtle" onClick={() => setModal(null)}>
                      取消
                    </button>
                    <button
                      className="btn danger-outline"
                      disabled={busy || (insideCount > 0 && !confirmDeleteNonEmptyFolder)}
                      onClick={() => void handleDeleteFolder()}
                    >
                      {insideCount > 0 ? `永久删除文件夹与 ${insideCount} 段视频` : "确认删除文件夹"}
                    </button>
                  </footer>
                </>
              );
            })()}

            {modal === "move-videos" && collection && (
              <>
                <p className="muted" style={{ margin: 0, fontSize: 13, lineHeight: 1.6 }}>
                  将所选的 <b>{movingRelPaths.length} 段视频</b> 在当前合辑内移动到目标子目录（同盘瞬移，保留手机拍摄标记）。
                </p>
                <label>
                  目标目录
                  <select
                    value={moveTargetFolderRel}
                    onChange={(e) => setMoveTargetFolderRel(e.target.value)}
                  >
                    <option value="">合辑根目录</option>
                    {collection.folders.map((f) => (
                      <option value={f.relPath} key={f.relPath}>
                        {f.relPath}
                      </option>
                    ))}
                  </select>
                </label>
                <footer>
                  <button className="btn subtle" onClick={() => setModal(null)}>
                    取消
                  </button>
                  <button
                    className="btn primary"
                    disabled={busy || movingRelPaths.length === 0}
                    onClick={() => void handleMoveVideosBatch(movingRelPaths, moveTargetFolderRel)}
                  >
                    移动到「{moveTargetFolderRel || "合辑根目录"}」
                  </button>
                </footer>
              </>
            )}

            {modal === "workspace" && (
              <>
                <p className="muted" style={{ margin: 0, fontSize: 13, lineHeight: 1.6 }}>
                  新建空白合辑默认保存在工作空间内，每个合辑独占一个真实磁盘目录；更换工作空间不影响已有合辑。
                </p>
                <div className="dir-preview">
                  <span>当前默认工作空间</span>
                  <strong>{library?.workspacePath || "尚未设置"}</strong>
                </div>
                <button className="btn" disabled={busy} onClick={() => void handlePickWorkspace()}>
                  <Icon name="folder" size={15} /> 选择或更换本地文件夹
                </button>
                <footer>
                  <button className="btn primary" onClick={() => setModal(null)}>
                    完成
                  </button>
                </footer>
              </>
            )}
          </div>
        </div>
      )}

      {/* 右下角悬浮轻提示 */}
      {toast && (
        <div className={`toast-float ${toast.isError ? "error" : ""}`} role="status" aria-live="polite">
          <i className="toast-dot" />
          <span>{toast.text}</span>
          <button title="关闭提示" onClick={() => setToast(null)}>
            <Icon name="close" size={14} />
          </button>
        </div>
      )}
    </div>
  );
}
