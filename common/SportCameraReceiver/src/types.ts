/// <reference types="vite/client" />

export interface DiscoveredDevice {
  serviceName: string;
  deviceId: string;
  platform: string;
  baseUrl: string;
}

export interface StudioCollectionReference {
  id: string;
  name: string;
  path: string;
  receiveFolderRelPath: string;
}

export interface StudioLibrary {
  schemaVersion: number;
  workspacePath: string | null;
  activeCollectionId: string | null;
  collections: StudioCollectionReference[];
}

export interface StudioFolder {
  relPath: string;
  name: string;
  parentRelPath: string | null;
  depth: number;
}

export interface TransferMarker {
  id: string;
  offset: number;
  createdAt: string;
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
  markers: TransferMarker[];
  etag: string;
  thumbnailPath?: string | null;
  downloadPath: string;
}

export interface PhoneSource {
  deviceId: string;
  deviceName: string;
  video: TransferVideo;
}

export interface StudioVideoItem {
  id: string;
  relPath: string;
  folderRelPath: string;
  path: string;
  fileName: string;
  origin: "phone" | "local";
  fileSize: number;
  modifiedAt: number;
  duration: number | null;
  width: number | null;
  height: number | null;
  fps: number | null;
  thumbnailUrl: string | null;
  phone: PhoneSource | null;
}

export interface StudioCollection extends StudioCollectionReference {
  folders: StudioFolder[];
  videos: StudioVideoItem[];
}

export interface MoveLocalResult {
  detail: StudioCollection;
  movedCount: number;
  firstRelPath: string | null;
}

export interface LibraryPayload {
  apiVersion: number;
  deviceName: string;
  mode: string;
  videos: TransferVideo[];
}

export interface SendQueue {
  queueId: string;
  deviceId: string;
  receiverId: string;
  state: "ready" | "receiving" | "interrupted" | "completed" | "cancelled";
  items: {
    video: TransferVideo;
    state: string;
    transferred: number;
    message: string | null;
  }[];
}

export interface ReceiveJob {
  id: string;
  device: DiscoveredDevice;
  collection: StudioCollectionReference;
  folderRelPath: string;
  queueId: string | null;
  state: "receiving" | "interrupted" | "completed";
  message: string | null;
  items: {
    video: TransferVideo;
    state: string;
    transferred: number;
    path: string | null;
    reused: boolean;
    message: string | null;
  }[];
}

export interface PairingQrSession {
  schema: string;
  endpoint: string;
  code: string;
  lanIp: string;
  port: number;
  receiverId: string;
  receiverName: string;
  platform: string;
  expiresAtMs: number;
  payloadJson: string;
}

export interface QrConnectedEvent {
  device: DiscoveredDevice;
  queueId: string | null;
  autoStarted: boolean;
  collectionName: string | null;
  folderRelPath: string | null;
}
