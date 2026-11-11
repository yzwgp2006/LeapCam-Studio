export interface DiscoveredDevice {
  serviceName: string;
  deviceId: string;
  platform: string;
  baseUrl: string;
}

export interface TransferVideo {
  id: string;
  fileName: string;
  createdAt: string;
  duration: number;
  fileSize: number;
  resolution: string;
  fps: number;
  preRecordDuration: number;
  markerCount: number;
  thumbnailPath?: string;
  downloadPath: string;
}

export interface LibraryPayload {
  apiVersion: number;
  deviceName: string;
  mode: string;
  videos: TransferVideo[];
}

export interface DownloadProgress {
  id: string;
  transferred: number;
  total: number;
  bytesPerSecond: number;
  state: "downloading" | "completed" | "failed";
  message?: string;
}

export interface AiToolStatus {
  opencodeReady: boolean;
  ffmpegReady: boolean;
  ffprobeReady: boolean;
  opencodeVersion?: string;
  ffmpegVersion?: string;
}

export interface AiSettingsStatus {
  upstreamUrl: string;
  model: string;
  hasApiKey: boolean;
  proxyUrl: string;
  tools: AiToolStatus;
}

export interface AnalysisFrame {
  timestamp: number;
  previewUrl: string;
}

export interface VideoAnalysis {
  id: string;
  sourcePath: string;
  fileName: string;
  duration: number;
  width: number;
  height: number;
  fps: number;
  frames: AnalysisFrame[];
}

export interface AiChatResponse {
  sessionId: string;
  text: string;
}

export interface AiMessage {
  role: "user" | "assistant";
  text: string;
}

export interface AiClip {
  title: string;
  start: number;
  end: number;
  reason: string;
}

export interface AiTimeline {
  sourceDuration: number;
  clips: AiClip[];
}

export interface ExportClipsResult {
  files: string[];
}
