const QUEUE_KEY = "sportcamera.prototype.sendQueue.v1";
const LIBRARY_KEY = "sportcamera.prototype.library.v1";

let sourceFiles = [
  { id: "src-01", name: "决赛_第一节_主机位.mov", origin: "Crimey · 手机下载", type: "phone", duration: "18:42", size: "3.24 GB", captured: "08-25 18:30", status: "analyzed", statusLabel: "已分析", scene: "scene-goal" },
  { id: "src-02", name: "决赛_第二节_边线机位.mov", origin: "Crimey · 手机下载", type: "phone", duration: "16:08", size: "2.87 GB", captured: "08-25 18:52", status: "analyzed", statusLabel: "已分析", scene: "scene-save" },
  { id: "src-03", name: "决赛_第三节_主机位.mov", origin: "Crimey · 手机下载", type: "phone", duration: "17:36", size: "3.08 GB", captured: "08-25 19:14", status: "pending", statusLabel: "检测中", scene: "scene-celebrate" },
  { id: "src-04", name: "半决赛_全场_超广角.mov", origin: "外部引用 · /Volumes/SPORT", type: "external", duration: "42:17", size: "7.92 GB", captured: "08-24 10:06", status: "analyzed", statusLabel: "已分析", scene: "scene-field" },
  { id: "src-05", name: "训练_快速攻防_03.mov", origin: "外部引用 · ~/Movies", type: "external", duration: "09:24", size: "1.66 GB", captured: "08-24 15:14", status: "pending", statusLabel: "待分析", scene: "scene-run" },
  { id: "src-06", name: "守门员专项训练.mov", origin: "外部引用 · ~/Movies", type: "external", duration: "12:50", size: "2.10 GB", captured: "08-23 16:41", status: "offline", statusLabel: "源文件离线", scene: "scene-team" },
  { id: "src-07", name: "赛前球员入场.mov", origin: "Crimey · 手机下载", type: "phone", duration: "06:38", size: "1.18 GB", captured: "08-25 18:08", status: "analyzed", statusLabel: "已分析", scene: "scene-celebrate" },
  { id: "src-08", name: "观众席_赛后互动.mov", origin: "外部引用 · /Volumes/SPORT", type: "external", duration: "04:08", size: "734 MB", captured: "08-25 20:02", status: "analyzed", statusLabel: "已分析", scene: "scene-team" },
];

let candidates = [
  { id: "cand-01", title: "禁区外远射", source: "决赛_第一节_主机位.mov", start: 1096.2, end: 1108.6, basis: "marker", basisLabel: "人工标记", reason: "标记点前 6 秒出现快速推进，射门动作与门将反应完整。", quality: "画面稳定", completeness: "动作完整", recommendation: "高", scene: "scene-goal", status: "confirmed", inPlan: true },
  { id: "cand-02", title: "门前连续扑救", source: "决赛_第二节_边线机位.mov", start: 723.8, end: 740.6, basis: "marker", basisLabel: "人工标记", reason: "标记附近出现两次连续扑救，主体无遮挡，动作持续完整。", quality: "轻微摇动", completeness: "动作完整", recommendation: "高", scene: "scene-save", status: "confirmed", inPlan: true },
  { id: "cand-03", title: "进球后庆祝", source: "决赛_第三节_主机位.mov", start: 302.1, end: 319.7, basis: "audio", basisLabel: "欢呼峰值", reason: "现场音量快速升高并持续 11 秒，画面主体聚集。", quality: "画面稳定", completeness: "可能缺少开头", recommendation: "高", scene: "scene-celebrate", status: "confirmed", inPlan: true },
  { id: "cand-04", title: "边路快速推进", source: "决赛_第一节_主机位.mov", start: 451.0, end: 472.0, basis: "motion", basisLabel: "快速运动", reason: "连续运动峰值超过赛事基线，三名球员完成边路推进。", quality: "轻微摇动", completeness: "动作完整", recommendation: "中", scene: "scene-run", status: "pending", inPlan: false },
  { id: "cand-05", title: "中场抢断反击", source: "决赛_第二节_边线机位.mov", start: 889.4, end: 901.2, basis: "marker", basisLabel: "人工标记", reason: "人工标记前 4 秒完成抢断，随后快速形成反击。", quality: "画面稳定", completeness: "动作完整", recommendation: "高", scene: "scene-field", status: "pending", inPlan: false },
  { id: "cand-06", title: "角球争顶", source: "决赛_第三节_主机位.mov", start: 622.8, end: 636.9, basis: "scene", basisLabel: "场景变化", reason: "画面从全景快速切换到禁区，多名球员集中争顶。", quality: "主体略远", completeness: "可能缺少结尾", recommendation: "中", scene: "scene-goal", status: "pending", inPlan: false },
  { id: "cand-07", title: "教练席即时反应", source: "观众席_赛后互动.mov", start: 88.2, end: 95.4, basis: "audio", basisLabel: "欢呼峰值", reason: "进球后教练席出现明显情绪反应，音频峰值清晰。", quality: "画面稳定", completeness: "动作完整", recommendation: "中", scene: "scene-team", status: "pending", inPlan: false },
  { id: "cand-08", title: "门将长传发动反击", source: "守门员专项训练.mov", start: 356.0, end: 368.2, basis: "motion", basisLabel: "快速运动", reason: "守门员长传后画面快速横移，候选来源当前离线。", quality: "主体清晰", completeness: "动作完整", recommendation: "中", scene: "scene-save", status: "pending", inPlan: false },
  { id: "cand-09", title: "观众席集体欢呼", source: "观众席_赛后互动.mov", start: 182.5, end: 191.3, basis: "audio", basisLabel: "欢呼峰值", reason: "高音量持续 8 秒，观众席动作集中。", quality: "低光可用", completeness: "动作完整", recommendation: "中", scene: "scene-celebrate", status: "pending", inPlan: false },
  { id: "cand-10", title: "赛前战术板讲解", source: "赛前球员入场.mov", start: 58.1, end: 77.5, basis: "scene", basisLabel: "场景变化", reason: "场景稳定但缺少明显运动或人工标记，不属于赛事高光。", quality: "画面稳定", completeness: "动作完整", recommendation: "低", scene: "scene-team", status: "excluded", inPlan: false },
];

const state = {
  page: "event",
  sourceFilter: "all",
  candidateFilter: "pending",
  selectedCandidateId: null,
  aiEnabled: false,
  queue: null,
  transfers: [
    { id: "transfer-01", name: "决赛_第三节_主机位.mov", scene: "scene-celebrate", progress: 56, state: "receiving", detail: "1.82 GB / 3.24 GB", speed: "36.4 MB/s" },
    { id: "transfer-02", name: "决赛_第三节_边线机位.mov", scene: "scene-save", progress: 64, state: "analyzing", detail: "下载完成 · 本地候选检测", speed: "LOCAL" },
  ],
  tasks: [
    { id: "task-01", name: "手机接收 · 决赛第三节", progress: 62, tone: "amber" },
    { id: "task-02", name: "基础候选 · 主机位", progress: 78, tone: "mint" },
    { id: "task-03", name: "导出 · 已确认片段", progress: 34, tone: "amber" },
  ],
  exported: 2,
  workspaceNext: "",
  exportingIds: new Set(),
};

// 工作空间与合辑仅存在于浏览器存储中；目录路径不触发任何磁盘操作。
let library = {
  workspacePath: null,
  activeCollectionId: "demo-tianjin",
  collections: [
    { id: "demo-tianjin", name: "夏季联赛 · 天津站", workspacePath: null, demo: true, sources: sourceFiles, candidates, exported: 2 },
    { id: "demo-training", name: "青训营 · 八月训练", workspacePath: null, demo: false, sources: [], candidates: [], exported: 0 },
  ],
};
let libraryStorageError = false;

const sceneClasses = new Set(["scene-goal", "scene-save", "scene-celebrate", "scene-run", "scene-field", "scene-team"]);

// 转义来自本地队列的文本，避免原型被手工篡改的存储内容注入。
function escapeHtml(value) {
  return String(value ?? "")
    .replaceAll("&", "&amp;")
    .replaceAll("<", "&lt;")
    .replaceAll(">", "&gt;")
    .replaceAll('"', "&quot;")
    .replaceAll("'", "&#039;");
}

// 将秒数格式化为素材时间码。
function formatTime(value) {
  const seconds = Math.max(0, Number(value) || 0);
  const minutes = Math.floor(seconds / 60);
  const remainder = seconds - minutes * 60;
  return `${String(minutes).padStart(2, "0")}:${remainder.toFixed(1).padStart(4, "0")}`;
}

// 将字节数格式化为传输容量。
function formatBytes(value) {
  let size = Number(value) || 0;
  const units = ["B", "KB", "MB", "GB"];
  let unit = 0;
  while (size >= 1024 && unit < units.length - 1) {
    size /= 1024;
    unit += 1;
  }
  return `${size.toFixed(unit < 2 ? 0 : 1)} ${units[unit]}`;
}

// 显示非阻塞操作反馈。
function showToast(message, tone = "") {
  const stack = document.getElementById("toast-stack");
  const toast = document.createElement("div");
  toast.className = `toast ${tone}`.trim();
  toast.textContent = message;
  stack.appendChild(toast);
  while (stack.children.length > 3) stack.firstElementChild.remove();
  window.setTimeout(() => toast.remove(), 2800);
}

function currentCollection() {
  return library.collections.find((item) => item.id === library.activeCollectionId);
}

function collectionDirectory(collection = currentCollection()) {
  return collection.workspacePath ? `${collection.workspacePath.replace(/\/$/, "")}/${collection.name}` : "";
}

// 已有合辑保留创建时的工作空间；更换默认位置只影响之后的新建操作。
function storeLibrary(next) {
  if (libraryStorageError) throw new Error("现有记录读取失败");
  localStorage.setItem(LIBRARY_KEY, JSON.stringify(next));
  library = next;
}

function rememberCollection() {
  currentCollection().exported = state.exported;
  try {
    storeLibrary(library);
  } catch {
    showToast("当前更改未能保存到浏览器，刷新后可能丢失", "amber");
  }
}

function restoreLibrary() {
  try {
    const raw = localStorage.getItem(LIBRARY_KEY);
    if (raw === null) return;
    const value = JSON.parse(raw);
    if (!value || !(value.workspacePath === null || typeof value.workspacePath === "string")
      || !Array.isArray(value.collections) || !value.collections.length
      || !value.collections.every((item) => item && typeof item.id === "string" && typeof item.name === "string"
        && (item.workspacePath === null || typeof item.workspacePath === "string")
        && Array.isArray(item.sources) && Array.isArray(item.candidates) && Number.isFinite(item.exported))
      || !value.collections.some((item) => item.id === value.activeCollectionId)) throw new Error("无效的合辑记录");
    library = value;
  } catch {
    libraryStorageError = true;
    showToast("工作空间记录读取失败，请检查浏览器存储后刷新；现有记录未被覆盖", "amber");
  }
}

function setDirectoryError(kind, message = "") {
  const element = document.getElementById(`${kind}-error`);
  element.textContent = message;
  element.hidden = !message;
}

function renderLibrary() {
  const collection = currentCollection();
  const path = collectionDirectory();
  document.getElementById("event-title").textContent = collection.name;
  document.getElementById("event-mark").textContent = collection.demo ? "TJ" : "辑";
  document.getElementById("event-subtitle").textContent = collection.workspacePath || "尚未选择工作空间";
  document.getElementById("event-switcher").title = path || "尚未选择工作空间";
  document.getElementById("collection-path").textContent = path || "请先选择工作空间";
  document.getElementById("settings-workspace-path").textContent = library.workspacePath || "尚未选择";
  document.getElementById("workspace-menu-path").textContent = library.workspacePath || "尚未选择工作空间";
  document.getElementById("change-workspace-button").textContent = library.workspacePath ? "更换位置" : "选择工作空间";
  document.getElementById("export-folder").textContent = path ? `${path}/导出` : "请先选择工作空间";
  document.getElementById("export-folder").title = path ? `${path}/导出（演示）` : "请先选择工作空间";
  renderReceiveDirectory();
  document.getElementById("collection-list").innerHTML = library.collections.map((item) => `
    <button data-collection-id="${escapeHtml(item.id)}" class="${item.id === collection.id ? "active" : ""}" aria-pressed="${item.id === collection.id}">
      <b>${escapeHtml(item.name)}</b><small>${item.sources.length} 原片 · ${item.candidates.filter((candidate) => candidate.status === "pending").length} 待确认</small>
      <small>${escapeHtml(item.workspacePath || "尚未选择工作空间")}</small>
    </button>
  `).join("");
  document.querySelector(".hero-copy h1").textContent = collection.demo ? "比赛结束后，高光已经在路上。" : "从第一段视频开始。";
  document.querySelector(".hero-copy > p:not(.eyebrow)").textContent = collection.demo
    ? "Crimey 已连接。下载完成一个视频后会立即开始本地候选检测，不需要等待整场传输完成。"
    : "从手机接收，或引用本地视频，开始整理这份合辑。";
  document.querySelector(".hero-signal").hidden = !collection.demo;
  document.querySelector(".dashboard-grid").hidden = !collection.demo;
  document.getElementById("metric-files").textContent = String(sourceFiles.length).padStart(2, "0");
  document.getElementById("metric-files-copy").textContent = sourceFiles.length ? "当前合辑的素材引用" : "等待添加素材";
}

function renderReceiveDirectory() {
  const transfer = state.queue && ["receiving", "completed"].includes(state.queue.status)
    ? state.transfers.find((item) => item.queueId === state.queue.queueId) : null;
  const name = transfer?.collectionName || currentCollection().name;
  document.getElementById("receive-collection-name").textContent = `接收到「${name}」（演示）`;
  document.getElementById("receive-directory").textContent = transfer?.directory
    || (state.queue?.status === "receiving" ? "接收位置以该任务确认时的合辑为准" : collectionDirectory() ? `${collectionDirectory()}/素材` : "请先选择工作空间");
}

// 切换合辑时同时切换素材、候选、导出统计，空合辑不会沿用示例内容。
function activateCollection(id, persist = true) {
  const collection = library.collections.find((item) => item.id === id);
  if (!collection) return;
  if (persist) {
    try {
      storeLibrary({ ...library, activeCollectionId: id });
    } catch {
      showToast("无法记住当前合辑，请检查浏览器存储后重试", "amber");
      return;
    }
  }
  sourceFiles = collection.sources;
  candidates = collection.candidates;
  state.exported = collection.exported;
  state.sourceFilter = "all";
  state.candidateFilter = "pending";
  state.selectedCandidateId = null;
  document.getElementById("global-search").value = "";
  document.getElementById("chat-input").value = "";
  document.querySelectorAll("[data-file-filter]").forEach((button) => button.classList.toggle("active", button.dataset.fileFilter === "all"));
  document.querySelectorAll("[data-candidate-filter]").forEach((button) => button.classList.toggle("active", button.dataset.candidateFilter === "pending"));
  document.getElementById("chat-log").innerHTML = `<article class="message assistant"><span>SC</span><div><p>${candidates.length
    ? "当前合辑已有本地高光候选，保留片段后可在这里继续整理。"
    : "当前合辑尚无高光候选。先添加素材，再整理需要保留的片段。"}</p></div></article>`;
  renderLibrary();
  renderSources();
  renderCandidates();
  renderCandidateInspector();
  renderAiWorkspace();
  document.getElementById("event-menu").classList.remove("visible");
}

function openSettings() {
  renderLibrary();
  document.getElementById("event-menu").classList.remove("visible");
  document.getElementById("settings-dialog").showModal();
}

function openWorkspace(next = "") {
  state.workspaceNext = next;
  document.getElementById("settings-dialog").close();
  document.getElementById("event-menu").classList.remove("visible");
  document.getElementById("workspace-dialog-title").textContent = library.workspacePath ? "更换工作空间位置" : "选择工作空间";
  const input = document.getElementById("workspace-path-input");
  input.value = library.workspacePath || "~/Movies/SportCamera";
  setDirectoryError("workspace");
  document.getElementById("workspace-dialog").showModal();
  input.focus();
  input.select();
}

function closeWorkspace() {
  document.getElementById("workspace-dialog").close();
  const next = state.workspaceNext;
  state.workspaceNext = "";
  if (next === "settings") openSettings();
}

function openCollectionDialog() {
  if (!library.workspacePath) return openWorkspace("create");
  document.getElementById("event-menu").classList.remove("visible");
  document.getElementById("collection-name-input").value = "今天的合辑";
  setDirectoryError("collection");
  updateCollectionPreview();
  document.getElementById("collection-dialog").showModal();
  document.getElementById("collection-name-input").focus();
  document.getElementById("collection-name-input").select();
}

function updateCollectionPreview() {
  const name = document.getElementById("collection-name-input").value.trim() || "合辑名称";
  document.getElementById("new-collection-path").textContent = `${library.workspacePath.replace(/\/$/, "")}/${name}`;
}

document.getElementById("workspace-form").addEventListener("submit", (event) => {
  event.preventDefault();
  let path = document.getElementById("workspace-path-input").value.trim().normalize("NFC");
  if (!/^(\/|~\/)/.test(path) || /[\\:\u0000-\u001f]/.test(path) || path.split("/").some((part) => part === "." || part === "..")) {
    return setDirectoryError("workspace", "请填写以 / 或 ~/ 开头的完整目录，不使用 .、..、冒号或反斜杠。");
  }
  path = path.replace(/\/+/g, "/").replace(/\/$/, "");
  if (!path) path = "/";
  if (path === "~") path = "~/";
  try {
    storeLibrary({ ...library, workspacePath: path, collections: library.collections.map((item) => item.workspacePath ? item : { ...item, workspacePath: path }) });
  } catch {
    return setDirectoryError("workspace", "无法保存位置，请检查浏览器是否允许本地存储后重试。");
  }
  const next = state.workspaceNext;
  state.workspaceNext = "";
  document.getElementById("workspace-dialog").close();
  renderLibrary();
  showToast("已记住工作空间位置（演示）");
  if (next === "create") openCollectionDialog();
  if (next === "settings") openSettings();
});

document.getElementById("collection-form").addEventListener("submit", (event) => {
  event.preventDefault();
  const name = document.getElementById("collection-name-input").value.trim().normalize("NFC");
  if (!name || name === "." || name === ".." || /[/\\:\u0000-\u001f]/.test(name)) {
    return setDirectoryError("collection", "请输入合辑名称，不能使用 /、反斜杠、冒号或单独的 .、..。");
  }
  if (library.collections.some((item) => item.workspacePath?.toLowerCase() === library.workspacePath.toLowerCase() && item.name.toLowerCase() === name.toLowerCase())) {
    return setDirectoryError("collection", "这个工作空间已有同名合辑，请换一个名称。");
  }
  const collection = { id: `collection-${Date.now()}-${Math.random().toString(16).slice(2)}`, name, workspacePath: library.workspacePath, demo: false, sources: [], candidates: [], exported: 0 };
  try {
    storeLibrary({ ...library, activeCollectionId: collection.id, collections: [...library.collections, collection] });
  } catch {
    return setDirectoryError("collection", "无法保存合辑，请检查浏览器是否允许本地存储后重试。");
  }
  document.getElementById("collection-dialog").close();
  activateCollection(collection.id, false);
  showPage("event");
  showToast(`已创建演示合辑「${name}」`);
});

document.getElementById("collection-name-input").addEventListener("input", () => { setDirectoryError("collection"); updateCollectionPreview(); });
document.getElementById("workspace-path-input").addEventListener("input", () => setDirectoryError("workspace"));
document.querySelectorAll("[data-close-directory]").forEach((button) => button.addEventListener("click", () => {
  if (button.dataset.closeDirectory === "workspace") closeWorkspace();
  else document.getElementById("collection-dialog").close();
}));
document.getElementById("workspace-dialog").addEventListener("cancel", (event) => { event.preventDefault(); closeWorkspace(); });
document.getElementById("change-workspace-button").addEventListener("click", () => openWorkspace("settings"));
document.getElementById("workspace-location-button").addEventListener("click", openSettings);
document.getElementById("menu-workspace-button").addEventListener("click", openSettings);

// 切换主工作区并同步导航状态。
function showPage(page) {
  if (!document.getElementById(`page-${page}`)) return;
  state.page = page;
  document.querySelectorAll(".page").forEach((node) => node.classList.toggle("active", node.id === `page-${page}`));
  document.querySelectorAll(".rail-button[data-page]").forEach((button) => button.classList.toggle("active", button.dataset.page === page));
  document.getElementById("event-menu").classList.remove("visible");
  if (page === "highlights") renderCandidates();
  if (page === "ai") renderAiWorkspace();
  if (page === "inbox") renderQueue();
}

// 渲染赛事引用文件列表。
function renderSources(query = "") {
  const normalized = query.trim().toLowerCase();
  const files = sourceFiles.filter((file) => {
    const filterMatches = state.sourceFilter === "all"
      || (state.sourceFilter === "phone" && file.type === "phone")
      || (state.sourceFilter === "offline" && file.status === "offline");
    return filterMatches && (!normalized || `${file.name} ${file.origin} ${file.statusLabel}`.toLowerCase().includes(normalized));
  });
  const table = document.getElementById("source-table");
  if (!files.length) {
    table.innerHTML = sourceFiles.length
      ? '<div class="queue-empty"><span>⌁</span><h3>没有匹配的原片</h3><p>清除搜索或更换文件筛选条件。</p></div>'
      : '<div class="queue-empty"><span>＋</span><h3>合辑还没有素材</h3><p>从手机接收，或使用上方“引用本地视频”添加素材。</p></div>';
    return;
  }
  table.innerHTML = files.map((file) => `
    <div class="source-row" data-source-id="${file.id}">
      <div class="source-thumb scene ${file.scene}"></div>
      <div class="source-name"><b>${escapeHtml(file.name)}</b><small>${escapeHtml(file.origin)}</small></div>
      <span class="source-cell">${file.duration}</span>
      <span class="source-cell">${file.size}</span>
      <span class="source-cell">${file.captured}</span>
      <span class="source-status ${file.status}"><i></i>${file.statusLabel}</span>
      <button data-source-action="${file.status === "offline" ? "relink" : "finder"}">${file.status === "offline" ? "重新定位" : "Finder"}</button>
    </div>
  `).join("");
}

// 统计候选状态并同步首页与导航数字。
function updateCandidateMetrics() {
  const pending = candidates.filter((item) => item.status === "pending").length;
  const confirmed = candidates.filter((item) => item.status === "confirmed").length;
  const excluded = candidates.filter((item) => item.status === "excluded").length;
  document.getElementById("pending-count").textContent = String(pending);
  document.getElementById("confirmed-count").textContent = String(confirmed);
  document.getElementById("excluded-count").textContent = String(excluded);
  document.getElementById("highlight-badge").textContent = String(pending);
  document.getElementById("metric-candidates").textContent = String(pending).padStart(2, "0");
  document.getElementById("metric-confirmed").textContent = String(confirmed).padStart(2, "0");
  document.getElementById("metric-exported").textContent = String(state.exported).padStart(2, "0");
  const markerCount = candidates.filter((item) => item.basis === "marker").length;
  document.getElementById("marker-candidate-count").textContent = String(markerCount);
  document.getElementById("context-marker-count").textContent = String(markerCount);
  const confirmedDuration = candidates.filter((item) => item.status === "confirmed").reduce((sum, item) => sum + item.end - item.start, 0);
  document.getElementById("metric-confirmed-copy").textContent = `总时长 ${formatTime(confirmedDuration)}`;
}

// 根据当前筛选渲染高光候选。
function renderCandidates(query = "") {
  updateCandidateMetrics();
  const normalized = query.trim().toLowerCase();
  const visible = candidates.filter((candidate) => {
    const filterMatches = state.candidateFilter === "marker"
      ? candidate.basis === "marker"
      : candidate.status === state.candidateFilter;
    const textMatches = !normalized || `${candidate.title} ${candidate.source} ${candidate.basisLabel}`.toLowerCase().includes(normalized);
    return filterMatches && textMatches;
  });
  const labels = { pending: "待确认高光", marker: "人工标记候选", confirmed: "已保留片段", excluded: "已排除候选" };
  document.getElementById("candidate-title").textContent = labels[state.candidateFilter];
  document.getElementById("candidate-summary").textContent = `${visible.length} 个候选 · ${state.candidateFilter === "pending" ? "人工标记优先显示" : "点击卡片查看依据和时间范围"}`;
  const grid = document.getElementById("candidate-grid");
  if (!visible.length) {
    grid.innerHTML = '<div class="queue-empty"><span>✓</span><h3>当前列表为空</h3><p>切换分类查看其他候选。</p></div>';
    return;
  }
  grid.innerHTML = visible.map((candidate) => `
    <article class="candidate-card ${candidate.id === state.selectedCandidateId ? "selected" : ""}" data-candidate-id="${candidate.id}">
      <div class="scene ${candidate.scene}">
        <span class="basis ${candidate.basis === "marker" ? "marker" : ""}">${candidate.basisLabel}</span>
        <time class="duration">${formatTime(candidate.end - candidate.start)}</time>
      </div>
      <div class="candidate-copy">
        <b>${candidate.title}</b>
        <p>${candidate.reason}</p>
        <div class="candidate-meta"><span class="recommendation ${candidate.recommendation === "中" ? "medium" : ""}">推荐 ${candidate.recommendation}</span><span>${formatTime(candidate.start)}</span></div>
      </div>
      <div class="candidate-actions">
        <button data-candidate-action="exclude">排除</button>
        <button class="keep" data-candidate-action="keep">${candidate.status === "confirmed" ? "已保留" : "保留"}</button>
      </div>
    </article>
  `).join("");
}

// 在右侧显示候选依据和可调时间范围。
function renderCandidateInspector() {
  const inspector = document.getElementById("candidate-inspector");
  const candidate = candidates.find((item) => item.id === state.selectedCandidateId);
  if (!candidate) {
    inspector.innerHTML = '<div class="inspector-empty"><span>⌁</span><b>选择一个候选</b><p>查看生成依据、画面质量和时间范围。</p></div>';
    return;
  }
  inspector.innerHTML = `
    <div class="inspector-preview scene ${candidate.scene}"><time>${formatTime(candidate.start)} – ${formatTime(candidate.end)}</time></div>
    <h2 class="inspector-title">${candidate.title}</h2>
    <p class="inspector-subtitle">${candidate.source}</p>
    <div class="evidence-list">
      <div class="evidence-row"><span>生成依据</span><b>${candidate.basisLabel}</b></div>
      <div class="evidence-row"><span>推荐等级</span><b>${candidate.recommendation}</b></div>
      <div class="evidence-row"><span>画面质量</span><b>${candidate.quality}</b></div>
      <div class="evidence-row"><span>动作完整性</span><b>${candidate.completeness}</b></div>
    </div>
    <div class="range-control"><span>片段范围</span><div class="range-values"><input id="range-start" type="number" step="0.1" value="${candidate.start.toFixed(1)}"><span>→</span><input id="range-end" type="number" step="0.1" value="${candidate.end.toFixed(1)}"></div></div>
    <div class="inspector-actions"><button class="ghost-button" data-inspector-action="exclude">排除候选</button><button class="primary-button" data-inspector-action="keep">${candidate.status === "confirmed" ? "更新并保留" : "保留片段"}</button></div>
  `;
}

// 更新候选状态并同步所有依赖界面。
function updateCandidate(candidateId, status) {
  const candidate = candidates.find((item) => item.id === candidateId);
  if (!candidate) return;
  candidate.status = status;
  candidate.inPlan = status === "confirmed";
  rememberCollection();
  renderLibrary();
  renderCandidates(document.getElementById("global-search").value);
  renderCandidateInspector();
  renderAiWorkspace();
  showToast(status === "confirmed" ? `已保留“${candidate.title}”` : `已排除“${candidate.title}”`, status === "confirmed" ? "" : "amber");
}

// 渲染 AI 上下文和独立片段计划。
function renderAiWorkspace() {
  const confirmed = candidates.filter((item) => item.status === "confirmed");
  const plan = confirmed.filter((item) => item.inPlan !== false);
  document.getElementById("context-count").textContent = String(confirmed.length);
  document.getElementById("context-list").innerHTML = confirmed.map((candidate) => `
    <div class="context-item" data-context-id="${candidate.id}"><div class="scene ${candidate.scene}"></div><div><b>${candidate.title}</b><small>${formatTime(candidate.end - candidate.start)}</small></div><button aria-label="从上下文移除">×</button></div>
  `).join("") || '<div class="queue-empty"><p>尚未保留任何高光候选</p></div>';
  document.getElementById("plan-list").innerHTML = plan.map((candidate, index) => `
    <div class="plan-item" data-plan-id="${candidate.id}"><span>${String(index + 1).padStart(2, "0")}</span><div><b>${candidate.title}</b><small>${formatTime(candidate.start)} – ${formatTime(candidate.end)}</small></div><button aria-label="从导出列表移除">×</button></div>
  `).join("") || '<div class="queue-empty"><p>从高光候选中保留片段后会出现在这里。</p></div>';
  const total = plan.reduce((sum, candidate) => sum + candidate.end - candidate.start, 0);
  document.getElementById("plan-count").textContent = `${plan.length} CLIPS`;
  document.getElementById("export-duration").textContent = formatTime(total);
  const exportButton = document.getElementById("export-button");
  const exporting = state.exportingIds.has(library.activeCollectionId);
  exportButton.textContent = exporting ? "正在演示导出…" : `导出 ${plan.length} 个独立片段`;
  exportButton.disabled = plan.length === 0 || exporting;
  document.getElementById("export-summary-copy").textContent = `${plan.length} 个独立 MP4 · 原始画幅`;
  document.getElementById("ai-mode-label").textContent = state.aiEnabled ? "VISION ENHANCED" : "LOCAL MODE";
  document.getElementById("privacy-copy").textContent = state.aiEnabled
    ? "视觉增强已启用。只发送候选关键帧和必要元数据。"
    : "无密钥本地模式。没有画面发送到外部服务。";
  const modelState = document.getElementById("model-state");
  modelState.classList.toggle("ai-on", state.aiEnabled);
  modelState.innerHTML = `<i></i>${state.aiEnabled ? "VISION READY" : "LOCAL READY"}`;
  const chatInput = document.getElementById("chat-input");
  const sendButton = document.getElementById("send-button");
  chatInput.disabled = !state.aiEnabled;
  sendButton.disabled = !state.aiEnabled || !chatInput.value.trim();
}

// 渲染后台任务和顶部任务状态。
function renderTasks() {
  const list = document.getElementById("task-list");
  list.innerHTML = state.tasks.map((task) => `
    <div class="task-item ${task.tone === "amber" ? "amber" : ""} ${task.progress >= 100 ? "complete" : ""}" data-task-id="${task.id}">
      <div class="task-copy"><b>${escapeHtml(task.name)}</b><span>${task.progress >= 100 ? "DONE" : `${Math.round(task.progress)}%`}</span></div>
      <div class="task-progress"><i style="width:${Math.min(100, task.progress)}%"></i></div>
    </div>
  `).join("");
  const running = state.tasks.filter((task) => task.progress < 100).length;
  document.getElementById("task-count").textContent = `${running} RUNNING`;
  document.getElementById("task-trigger-copy").textContent = running ? `${running} 个任务进行中` : "任务已全部完成";
}

// 创建可被进度循环推进的 Mock 任务。
function addTask(name, tone = "mint", progress = 0) {
  const task = { id: `task-${Date.now()}-${Math.random().toString(16).slice(2)}`, name, progress, tone };
  state.tasks.unshift(task);
  renderTasks();
  return task;
}

// 安全读取 iPhone 原型写入的待发送队列。
function readQueue() {
  try {
    const stored = localStorage.getItem(QUEUE_KEY);
    if (!stored) return null;
    const value = JSON.parse(stored);
    if (
      value?.version !== 1
      || !Array.isArray(value.videos)
      || !value.videos.every((video) => video?.id && video?.fileName && Number.isFinite(video.duration))
    ) return null;
    return value;
  } catch {
    return null;
  }
}

// 写回队列状态并通知同源 iPhone 原型。
function writeQueue(queue) {
  state.queue = queue;
  localStorage.setItem(QUEUE_KEY, JSON.stringify(queue));
  renderQueue();
}

// 提供无需先打开 iPhone 原型的演示队列。
function createDemoQueue() {
  return {
    version: 1,
    queueId: `queue-demo-${Date.now()}`,
    device: { id: "crimey", name: "Crimey" },
    event: { id: "event-tianjin", name: "夏季联赛 · 天津站", date: "2026-08-25" },
    createdAt: new Date().toISOString(),
    status: "ready",
    videos: [
      { id: "phone-21", fileName: "决赛_第四节_主机位.mov", duration: 1124, sizeBytes: 3450000000, label: "2 个标记", scene: "scene-goal", markers: [{ time: 388.2, type: "精彩" }, { time: 904.5, type: "精彩" }] },
      { id: "phone-22", fileName: "决赛_第四节_边线机位.mov", duration: 1088, sizeBytes: 2810000000, label: "1 个标记", scene: "scene-save", markers: [{ time: 390.1, type: "精彩" }] },
      { id: "phone-23", fileName: "赛后球员庆祝.mov", duration: 245, sizeBytes: 980000000, label: "已标记", scene: "scene-celebrate", markers: [{ time: 62.0, type: "庆祝" }] },
    ],
  };
}

// 渲染待发送队列、徽标和确认按钮状态。
function renderQueue() {
  state.queue = readQueue();
  renderReceiveDirectory();
  const queue = state.queue;
  const ready = queue && queue.status === "ready";
  const visibleCount = ready ? queue.videos.length : 0;
  document.getElementById("queue-badge").textContent = String(visibleCount);
  document.getElementById("queue-nav-count").textContent = String(visibleCount);
  document.getElementById("accept-queue-button").disabled = !ready;
  const card = document.getElementById("queue-card");
  if (!queue || queue.status === "cancelled") {
    document.getElementById("queue-status-copy").textContent = "等待 iPhone 创建待发送队列";
    card.innerHTML = '<div class="queue-empty"><span>↓</span><h3>暂无待发送视频</h3><p>在 iPhone 媒体库中选择视频，然后点击“传到电脑”。</p><a href="../../../../LeapCam/ios/Design/iPhonePrototype/index.html">打开 iPhone 原型</a></div>';
    return;
  }
  const totalBytes = queue.videos.reduce((sum, video) => sum + Number(video.sizeBytes || 0), 0);
  const statusLabels = { ready: "等待确认接收", receiving: "Mac 正在接收", completed: "队列已完成" };
  document.getElementById("queue-status-copy").textContent = `${queue.device?.name || "iPhone"} · ${statusLabels[queue.status] || queue.status}`;
  card.innerHTML = `
    <div class="queue-content">
      <div class="queue-heading"><span>IOS</span><div><b>手机待发送视频</b><small>${escapeHtml(queue.device?.name || "iPhone")} · ${queue.videos.length} 个视频 · ${statusLabels[queue.status] || queue.status}</small></div></div>
      <div class="queue-total"><b>${formatBytes(totalBytes)}</b><span>预计接收容量</span></div>
      <div class="queue-files">${queue.videos.map((video) => {
        const scene = sceneClasses.has(video.scene) ? video.scene : "scene-field";
        return `<div class="queue-file"><div class="scene ${scene}"></div><div><b>${escapeHtml(video.fileName)}</b><small>${formatTime(video.duration)} · ${escapeHtml(video.label || `${video.markers?.length || 0} 个标记`)}</small></div></div>`;
      }).join("")}</div>
    </div>
  `;
}

// 将当前待发送队列转为接收和分析任务。
function acceptQueue() {
  const queue = readQueue();
  if (!queue || queue.status !== "ready") return;
  if (!collectionDirectory()) return openWorkspace();
  const collection = currentCollection();
  const directory = `${collectionDirectory()}/素材`;
  queue.status = "receiving";
  queue.acceptedAt = new Date().toISOString();
  queue.videos.forEach((video) => {
    if (state.transfers.some((item) => item.id === video.id)) return;
    state.transfers.unshift({
      id: video.id,
      name: video.fileName,
      scene: sceneClasses.has(video.scene) ? video.scene : "scene-field",
      progress: 0,
      state: "receiving",
      detail: `0 B / ${formatBytes(video.sizeBytes)}`,
      speed: "连接中",
      sizeBytes: video.sizeBytes,
      markers: video.markers || [],
      queueId: queue.queueId,
      collectionName: collection.name,
      directory,
    });
    addTask(`手机接收 · ${video.fileName}`, "amber", 0);
  });
  writeQueue(queue);
  renderTransfers();
  showToast(`开始接收 ${queue.videos.length} 个视频`, "amber");
}

// 渲染传输与本地分析的渐进状态。
function renderTransfers() {
  const list = document.getElementById("transfer-list");
  list.innerHTML = state.transfers.map((transfer) => {
    const label = transfer.state === "receiving" ? `${Math.round(transfer.progress)}%` : transfer.state === "analyzing" ? "LOCAL" : "DONE";
    const detail = transfer.state === "receiving"
      ? `${transfer.detail} · ${transfer.speed}`
      : transfer.state === "analyzing"
        ? "下载完成 · 正在建立基础高光候选"
        : "已建立文件引用 · 候选可查看";
    return `<div class="transfer-item ${transfer.state}"><div class="scene ${transfer.scene}"></div><div class="transfer-copy"><b>${escapeHtml(transfer.name)}</b><p>${detail}</p>${transfer.directory ? `<p class="transfer-directory">演示位置：${escapeHtml(transfer.directory)}</p>` : ""}<div class="progress-bar"><i style="width:${Math.min(100, transfer.progress)}%"></i></div></div><div class="transfer-stats"><b>${label}</b><small>${transfer.state === "receiving" ? transfer.speed : transfer.state === "analyzing" ? "NO API KEY" : "REFERENCE READY"}</small></div></div>`;
  }).join("");
  document.getElementById("receiving-count").textContent = String(state.transfers.filter((item) => item.state !== "completed").length);
}

// 模拟导出独立片段并加入任务中心。
function exportClips() {
  const clips = candidates.filter((item) => item.status === "confirmed" && item.inPlan !== false);
  if (!clips.length) return;
  if (!collectionDirectory()) return openWorkspace();
  const collection = currentCollection();
  if (state.exportingIds.has(collection.id)) return;
  state.exportingIds.add(collection.id);
  renderAiWorkspace();
  const task = addTask(`导出 · ${clips.length} 个独立 MP4`, "amber", 0);
  const timer = window.setInterval(() => {
    task.progress = Math.min(100, task.progress + 8 + Math.random() * 10);
    renderTasks();
    if (task.progress >= 100) {
      window.clearInterval(timer);
      state.exportingIds.delete(collection.id);
      collection.exported += clips.length;
      try { storeLibrary(library); } catch { showToast("演示导出记录未能保存", "amber"); }
      if (collection.id === library.activeCollectionId) {
        state.exported = collection.exported;
        updateCandidateMetrics();
        renderAiWorkspace();
      }
      showToast(`「${collection.name}」的 ${clips.length} 个片段演示导出完成`);
    }
  }, 260);
}

// 将 AI 设置切换为视觉增强模式。
function enableAi() {
  state.aiEnabled = true;
  document.getElementById("settings-dialog").close();
  document.getElementById("enable-ai-button").textContent = "视觉 AI 已启用";
  renderAiWorkspace();
  showToast("视觉 AI 增强已启用，基础候选仍保留本地依据");
}

document.addEventListener("click", (event) => {
  const pageButton = event.target.closest("[data-page]");
  if (pageButton) showPage(pageButton.dataset.page);

  const fileFilter = event.target.closest("[data-file-filter]");
  if (fileFilter) {
    state.sourceFilter = fileFilter.dataset.fileFilter;
    document.querySelectorAll("[data-file-filter]").forEach((button) => button.classList.toggle("active", button === fileFilter));
    renderSources(document.getElementById("global-search").value);
  }

  const candidateFilter = event.target.closest("[data-candidate-filter]");
  if (candidateFilter) {
    state.candidateFilter = candidateFilter.dataset.candidateFilter;
    document.querySelectorAll("[data-candidate-filter]").forEach((button) => button.classList.toggle("active", button === candidateFilter));
    state.selectedCandidateId = null;
    renderCandidates(document.getElementById("global-search").value);
    renderCandidateInspector();
  }

  const candidateCard = event.target.closest("[data-candidate-id]");
  if (candidateCard && !event.target.closest("[data-candidate-action]")) {
    state.selectedCandidateId = candidateCard.dataset.candidateId;
    renderCandidates(document.getElementById("global-search").value);
    renderCandidateInspector();
  }

  const candidateAction = event.target.closest("[data-candidate-action]");
  if (candidateAction) {
    event.stopPropagation();
    const card = candidateAction.closest("[data-candidate-id]");
    updateCandidate(card.dataset.candidateId, candidateAction.dataset.candidateAction === "keep" ? "confirmed" : "excluded");
  }

  const inspectorAction = event.target.closest("[data-inspector-action]");
  if (inspectorAction && state.selectedCandidateId) {
    const candidate = candidates.find((item) => item.id === state.selectedCandidateId);
    if (candidate && inspectorAction.dataset.inspectorAction === "keep") {
      const start = Number(document.getElementById("range-start").value);
      const end = Number(document.getElementById("range-end").value);
      if (!Number.isFinite(start) || !Number.isFinite(end) || start < 0 || end <= start) return showToast("片段时间范围无效", "amber");
      candidate.start = start;
      candidate.end = end;
    }
    updateCandidate(state.selectedCandidateId, inspectorAction.dataset.inspectorAction === "keep" ? "confirmed" : "excluded");
  }

  const sourceAction = event.target.closest("[data-source-action]");
  if (sourceAction) {
    const source = sourceFiles.find((item) => item.id === sourceAction.closest("[data-source-id]").dataset.sourceId);
    if (sourceAction.dataset.sourceAction === "relink") {
      source.status = "pending";
      source.statusLabel = "重新索引";
      source.origin = "外部引用 · ~/Movies/Relinked";
      rememberCollection();
      renderSources();
      addTask(`重新索引 · ${source.name}`, "mint", 6);
      showToast("源文件已重新定位，正在验证媒体参数");
    } else showToast(`已在 Finder 中定位 ${source.name}`);
  }
});

document.getElementById("global-search").addEventListener("input", (event) => {
  if (state.page === "event") renderSources(event.target.value);
  if (state.page === "highlights") renderCandidates(event.target.value);
});
document.addEventListener("keydown", (event) => {
  if ((event.metaKey || event.ctrlKey) && event.key.toLowerCase() === "k") {
    if (document.querySelector("dialog[open]")) return;
    event.preventDefault();
    document.getElementById("global-search").focus();
  }
});

document.getElementById("event-switcher").addEventListener("click", (event) => {
  event.stopPropagation();
  document.getElementById("event-menu").classList.toggle("visible");
});
document.getElementById("event-menu").addEventListener("click", (event) => {
  const button = event.target.closest("[data-collection-id]");
  if (button) activateCollection(button.dataset.collectionId);
});
document.getElementById("create-event").addEventListener("click", openCollectionDialog);

document.getElementById("task-trigger").addEventListener("click", (event) => {
  event.stopPropagation();
  document.getElementById("task-panel").classList.toggle("visible");
});
document.getElementById("task-rail-button").addEventListener("click", (event) => {
  event.stopPropagation();
  document.getElementById("task-panel").classList.toggle("visible");
});
document.addEventListener("click", (event) => {
  if (!event.target.closest("#task-panel, #task-trigger, #task-rail-button")) document.getElementById("task-panel").classList.remove("visible");
  if (!event.target.closest("#event-menu, #event-switcher")) document.getElementById("event-menu").classList.remove("visible");
});
document.getElementById("clear-tasks").addEventListener("click", () => {
  state.tasks = state.tasks.filter((task) => task.progress < 100);
  renderTasks();
  showToast("已清理完成任务");
});

document.getElementById("reference-file-button").addEventListener("click", () => {
  if (!collectionDirectory()) return openWorkspace();
  const file = { id: `src-${Date.now()}`, name: "新引用_边线训练.mov", origin: "外部引用 · /Volumes/SPORT", type: "external", duration: "11:08", size: "2.04 GB", captured: "08-28 16:32", status: "pending", statusLabel: "索引中", scene: "scene-run" };
  sourceFiles.unshift(file);
  rememberCollection();
  renderLibrary();
  renderSources();
  addTask(`本地索引 · ${file.name}`, "mint", 2);
  showToast("已引用原文件，不会复制视频");
});

document.getElementById("enable-ai-button").addEventListener("click", () => document.getElementById("settings-dialog").showModal());
document.getElementById("settings-button").addEventListener("click", openSettings);
document.getElementById("test-ai-button").addEventListener("click", (event) => {
  const button = event.currentTarget;
  button.disabled = true;
  button.textContent = "正在测试…";
  window.setTimeout(() => {
    document.querySelectorAll(".capability-row b").forEach((node) => { node.textContent = "READY"; node.classList.add("ready"); });
    button.disabled = false;
    button.textContent = "连接与能力正常";
    showToast("服务支持图片输入与工具调用");
  }, 900);
});
document.getElementById("save-ai-button").addEventListener("click", enableAi);

document.getElementById("chat-input").addEventListener("input", (event) => {
  document.getElementById("send-button").disabled = !state.aiEnabled || !event.target.value.trim();
});
document.getElementById("send-button").addEventListener("click", () => {
  const input = document.getElementById("chat-input");
  const value = input.value.trim();
  if (!value || !state.aiEnabled) return;
  const log = document.getElementById("chat-log");
  const collectionId = library.activeCollectionId;
  log.insertAdjacentHTML("beforeend", `<article class="message user"><span>YOU</span><div><p>${escapeHtml(value)}</p></div></article><article class="message assistant pending-message"><span>AI</span><div><p>正在比较候选关键帧与动作完整性…</p></div></article>`);
  input.value = "";
  document.getElementById("send-button").disabled = true;
  log.scrollTo({ top: log.scrollHeight, behavior: "smooth" });
  window.setTimeout(() => {
    if (collectionId !== library.activeCollectionId) return;
    const pending = log.querySelector(".pending-message");
    if (pending) pending.outerHTML = '<article class="message assistant"><span>AI</span><div><p>三个已确认片段中，禁区外远射和连续扑救的动作完整性最好；庆祝片段建议向前扩展 2 秒，以保留进球后的第一反应。</p><div class="evidence"><b>视觉增强依据</b><span>动作完整</span><span>主体清晰</span><span>庆祝片段需扩展</span></div></div></article>';
    log.scrollTo({ top: log.scrollHeight, behavior: "smooth" });
  }, 1300);
});
document.querySelectorAll(".quick-prompts button").forEach((button) => button.addEventListener("click", () => {
  if (!state.aiEnabled) return showToast("基础候选可直接导出；启用视觉 AI 后可使用对话增强", "amber");
  document.getElementById("chat-input").value = button.textContent;
  document.getElementById("send-button").disabled = false;
}));

document.getElementById("context-list").addEventListener("click", (event) => {
  const button = event.target.closest("button");
  if (!button) return;
  const candidate = candidates.find((item) => item.id === button.closest("[data-context-id]").dataset.contextId);
  candidate.inPlan = false;
  rememberCollection();
  renderAiWorkspace();
  showToast(`已从导出列表移除“${candidate.title}”`, "amber");
});
document.getElementById("plan-list").addEventListener("click", (event) => {
  const button = event.target.closest("button");
  if (!button) return;
  const candidate = candidates.find((item) => item.id === button.closest("[data-plan-id]").dataset.planId);
  candidate.inPlan = false;
  rememberCollection();
  renderAiWorkspace();
  showToast(`已从导出列表移除“${candidate.title}”`, "amber");
});
document.getElementById("export-folder").addEventListener("click", () => {
  if (!collectionDirectory()) return openWorkspace();
  showToast(`演示导出位置：${collectionDirectory()}/导出`);
});
document.getElementById("export-button").addEventListener("click", exportClips);

document.getElementById("confirm-visible").addEventListener("click", () => {
  if (!state.selectedCandidateId) return showToast("先选择一个候选查看依据", "amber");
  updateCandidate(state.selectedCandidateId, "confirmed");
});
document.getElementById("candidate-sort").addEventListener("click", () => {
  candidates.sort((left, right) => Number(right.basis === "marker") - Number(left.basis === "marker"));
  renderCandidates(document.getElementById("global-search").value);
  showToast("已将人工标记候选置顶");
});

document.getElementById("demo-queue-button").addEventListener("click", () => {
  writeQueue(createDemoQueue());
  showToast("已载入 iPhone 演示待发送队列", "amber");
});
document.getElementById("accept-queue-button").addEventListener("click", acceptQueue);
document.getElementById("scan-button").addEventListener("click", () => showToast("已发现 Crimey · 同一 Wi-Fi"));
document.getElementById("manual-button").addEventListener("click", () => showToast("手工地址用于 Bonjour 无法发现时连接"));

window.addEventListener("storage", (event) => {
  if (event.key === QUEUE_KEY) renderQueue();
});

window.setInterval(() => {
  const queue = readQueue();
  if (JSON.stringify(queue) !== JSON.stringify(state.queue)) renderQueue();

  state.transfers.forEach((transfer) => {
    if (transfer.state === "receiving") {
      transfer.progress = Math.min(100, transfer.progress + 2 + Math.random() * 4);
      transfer.speed = `${(31 + Math.random() * 9).toFixed(1)} MB/s`;
      if (transfer.sizeBytes) transfer.detail = `${formatBytes(transfer.sizeBytes * transfer.progress / 100)} / ${formatBytes(transfer.sizeBytes)}`;
      if (transfer.progress >= 100) {
        transfer.state = "analyzing";
        transfer.progress = 0;
        addTask(`基础候选 · ${transfer.name}`, "mint", 0);
        showToast(`${transfer.name} 下载完成，立即开始本地候选检测`);
      }
    } else if (transfer.state === "analyzing") {
      transfer.progress = Math.min(100, transfer.progress + 5 + Math.random() * 7);
      if (transfer.progress >= 100) {
        transfer.state = "completed";
        showToast(`${transfer.name} 已生成基础候选`);
      }
    }
  });
  renderTransfers();

  state.tasks.forEach((task) => {
    if (task.progress < 100) task.progress = Math.min(100, task.progress + 1 + Math.random() * 2.5);
  });
  renderTasks();

  const activeQueue = readQueue();
  if (activeQueue?.status === "receiving") {
    const queueTransfers = activeQueue.videos.map((video) => state.transfers.find((item) => item.id === video.id)).filter(Boolean);
    if (queueTransfers.length === activeQueue.videos.length && queueTransfers.every((item) => item.state === "completed")) {
      activeQueue.status = "completed";
      activeQueue.completedAt = new Date().toISOString();
      writeQueue(activeQueue);
      showToast("iPhone 待发送队列全部完成");
    }
  }
}, 900);

const requestedPage = new URLSearchParams(window.location.search).get("page");
if (["event", "highlights", "ai", "inbox"].includes(requestedPage)) state.page = requestedPage;
restoreLibrary();
activateCollection(library.activeCollectionId, false);
renderTasks();
renderTransfers();
renderQueue();
showPage(state.page);
if (!library.workspacePath && !libraryStorageError) openWorkspace();
