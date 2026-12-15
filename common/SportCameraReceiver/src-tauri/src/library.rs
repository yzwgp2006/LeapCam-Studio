use base64::{engine::general_purpose::STANDARD as BASE64, Engine as _};
use serde::{Deserialize, Serialize};
use std::{
    collections::{HashMap, HashSet},
    fs::{self, OpenOptions},
    io::Write,
    path::{Component, Path, PathBuf},
    time::{SystemTime, UNIX_EPOCH},
};
use tauri::{AppHandle, Manager, State};
use tokio::sync::Mutex;
use uuid::Uuid;

const SCHEMA_VERSION: u32 = 1;
const PHONE_META_VERSION: u32 = 1;
const MAX_SCAN_DEPTH: usize = 6;
const VIDEO_EXTENSIONS: [&str; 3] = ["mov", "mp4", "m4v"];

/// 合辑索引与手机元数据的修改共用一把锁，避免切换合辑或并行接收丢失更新。
pub struct LibraryState {
    store: Mutex<LibraryStore>,
}

impl LibraryState {
    pub fn new(index_path: PathBuf) -> Self {
        Self {
            store: Mutex::new(LibraryStore { index_path }),
        }
    }
}

struct LibraryStore {
    index_path: PathBuf,
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LibraryIndex {
    schema_version: u32,
    workspace_path: Option<String>,
    pub active_collection_id: Option<String>,
    pub collections: Vec<CollectionReference>,
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CollectionReference {
    pub id: String,
    pub name: String,
    pub path: String,
    #[serde(default)]
    pub receive_folder_rel_path: String,
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StudioFolder {
    pub rel_path: String,
    pub name: String,
    pub parent_rel_path: Option<String>,
    pub depth: usize,
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PhoneSource {
    pub device_id: String,
    #[serde(default)]
    pub device_name: String,
    pub video: crate::TransferVideo,
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct PhoneMetadataRecord {
    id: String,
    rel_path: String,
    file_size: u64,
    modified_at: u64,
    preview_file: String,
    phone: PhoneSource,
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct PhoneMetadataFile {
    schema_version: u32,
    items: Vec<PhoneMetadataRecord>,
}

/// 兼容平滑读取旧版 `.leapcam/collection.json` 中的手机接收记录（忽略旧外部引用）。
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct LegacyCollectionFile {
    sources: Vec<LegacySourceRecord>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct LegacySourceRecord {
    id: String,
    path: String,
    origin: String,
    file_size: u64,
    modified_at: u64,
    #[serde(default)]
    preview_file: String,
    phone: Option<LegacyPhoneSource>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct LegacyPhoneSource {
    device_id: String,
    video: crate::TransferVideo,
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StudioVideoItem {
    pub id: String,
    pub rel_path: String,
    pub folder_rel_path: String,
    pub path: String,
    pub file_name: String,
    pub origin: String, // "phone" | "local"
    pub file_size: u64,
    pub modified_at: u64,
    pub duration: Option<f64>,
    pub width: Option<u32>,
    pub height: Option<u32>,
    pub fps: Option<f64>,
    pub thumbnail_url: Option<String>,
    pub phone: Option<PhoneSource>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CollectionDetail {
    #[serde(flatten)]
    pub reference: CollectionReference,
    pub folders: Vec<StudioFolder>,
    pub videos: Vec<StudioVideoItem>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MoveLocalResult {
    pub detail: CollectionDetail,
    pub moved_count: usize,
    pub first_rel_path: Option<String>,
}

impl LibraryStore {
    /// 只有索引文件不存在表示首次使用；损坏或无权限的索引不得按空库覆盖。
    fn index(&self) -> Result<LibraryIndex, String> {
        let data = match fs::read(&self.index_path) {
            Ok(data) => data,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                return Ok(LibraryIndex {
                    schema_version: SCHEMA_VERSION,
                    workspace_path: None,
                    active_collection_id: None,
                    collections: Vec::new(),
                });
            }
            Err(error) => return Err(format!("无法读取合辑索引：{error}")),
        };
        let index: LibraryIndex = serde_json::from_slice(&data)
            .map_err(|_| "合辑索引内容损坏，请保留原文件并检查，不会覆盖已有记录")?;
        if index.schema_version != SCHEMA_VERSION {
            return Err("合辑索引版本不受支持，请使用匹配的客户端".into());
        }
        Ok(index)
    }

    fn set_workspace(&self, path: &str) -> Result<LibraryIndex, String> {
        let mut index = self.index()?;
        let path = fs::canonicalize(path).map_err(|error| format!("工作空间不可用：{error}"))?;
        if !path.is_dir() {
            return Err("请选择已有文件夹作为工作空间".into());
        }
        index.workspace_path = Some(path.to_string_lossy().into_owned());
        write_json(&self.index_path, &index)?;
        Ok(index)
    }

    /// 独占创建全新合辑目录，并初始化默认「素材 / 成片」目录。
    fn create_collection(&self, name: &str) -> Result<LibraryIndex, String> {
        let name = validate_folder_segment(name, "合辑名称")?;
        let mut index = self.index()?;
        let workspace = Path::new(index.workspace_path.as_deref().ok_or("请先选择工作空间")?);
        if !workspace.is_dir() {
            return Err("工作空间不可用，请检查磁盘或在设置中选择新位置".into());
        }
        let path = workspace.join(&name);
        fs::create_dir(&path).map_err(|error| {
            if error.kind() == std::io::ErrorKind::AlreadyExists {
                "此位置已有同名文件或文件夹，请换一个合辑名称或改用「导入已有文件夹」".to_string()
            } else {
                format!("无法创建合辑目录：{error}")
            }
        })?;
        for child in ["素材", "成片"] {
            fs::create_dir_all(path.join(child))
                .map_err(|error| format!("无法初始化合辑子目录：{error}"))?;
        }
        let reference = CollectionReference {
            id: Uuid::new_v4().to_string(),
            name,
            path: path.to_string_lossy().into_owned(),
            receive_folder_rel_path: "素材".into(),
        };
        index.active_collection_id = Some(reference.id.clone());
        index.collections.insert(0, reference);
        write_json(&self.index_path, &index)
            .map_err(|error| format!("合辑目录已创建，但索引保存失败：{error}"))?;
        Ok(index)
    }

    /// 原地导入已有本地文件夹为合辑：不复制原文件、不强制建多余目录，保留原有目录结构。
    fn import_existing_collection(&self, raw_path: &str) -> Result<LibraryIndex, String> {
        let canonical = fs::canonicalize(raw_path)
            .map_err(|error| format!("所选文件夹不可用：{error}"))?;
        if !canonical.is_dir() {
            return Err("请选择电脑上已有的文件夹".into());
        }
        let path_text = canonical.to_string_lossy().into_owned();
        let mut index = self.index()?;
        if let Some(existing) = index.collections.iter().find(|c| c.path == path_text) {
            index.active_collection_id = Some(existing.id.clone());
            write_json(&self.index_path, &index)?;
            return Ok(index);
        }
        let name = canonical
            .file_name()
            .and_then(|v| v.to_str())
            .filter(|v| !v.is_empty())
            .ok_or("所选目录名称无效")?
            .to_string();
        let folders = scan_folders_only(&canonical);
        let default_recv = if canonical.join("素材").is_dir() {
            "素材".to_string()
        } else if let Some(first) = folders.first() {
            first.rel_path.clone()
        } else {
            String::new()
        };
        let reference = CollectionReference {
            id: Uuid::new_v4().to_string(),
            name,
            path: path_text,
            receive_folder_rel_path: default_recv,
        };
        index.active_collection_id = Some(reference.id.clone());
        index.collections.insert(0, reference);
        write_json(&self.index_path, &index)?;
        Ok(index)
    }

    fn collection_ref(&self, id: &str) -> Result<CollectionReference, String> {
        let reference = self
            .index()?
            .collections
            .into_iter()
            .find(|item| item.id == id)
            .ok_or("合辑不存在，请重新选择")?;
        if !Path::new(&reference.path).is_dir() {
            return Err(format!("无法访问合辑「{}」，原目录不存在或磁盘未挂载", reference.name));
        }
        Ok(reference)
    }

    fn select_collection(&self, id: &str) -> Result<LibraryIndex, String> {
        self.collection_ref(id)?;
        let mut index = self.index()?;
        index.active_collection_id = Some(id.to_string());
        write_json(&self.index_path, &index)?;
        Ok(index)
    }

    /// 从合辑列表移除；默认仅移除索引、保留磁盘原文件，仅当用户显式确认时才删除磁盘目录。
    fn remove_collection(&self, id: &str, delete_files: bool) -> Result<LibraryIndex, String> {
        let mut index = self.index()?;
        let pos = index
            .collections
            .iter()
            .position(|c| c.id == id)
            .ok_or("要移除的合辑不存在")?;
        let removed = index.collections.remove(pos);
        if index.active_collection_id.as_deref() == Some(id) {
            index.active_collection_id = index.collections.first().map(|c| c.id.clone());
        }
        write_json(&self.index_path, &index)?;
        if delete_files {
            let dir = Path::new(&removed.path);
            if dir.is_dir() {
                fs::remove_dir_all(dir)
                    .map_err(|error| format!("已从列表移除合辑，但删除磁盘目录失败：{error}"))?;
            }
        }
        Ok(index)
    }

    fn set_receive_folder(&self, id: &str, folder_rel_path: &str) -> Result<CollectionDetail, String> {
        let clean = normalize_rel_path(folder_rel_path)?;
        let mut index = self.index()?;
        let col = index
            .collections
            .iter_mut()
            .find(|c| c.id == id)
            .ok_or("合辑不存在")?;
        let dir = resolve_safe_subdir(Path::new(&col.path), &clean)?;
        if !dir.is_dir() {
            return Err("所选接收子目录不存在，请先创建或刷新目录".into());
        }
        col.receive_folder_rel_path = clean;
        write_json(&self.index_path, &index)?;
        self.detail(id)
    }

    fn create_folder(&self, id: &str, parent_rel_path: &str, name: &str) -> Result<CollectionDetail, String> {
        let col = self.collection_ref(id)?;
        let clean_parent = normalize_rel_path(parent_rel_path)?;
        let segment = validate_folder_segment(name, "文件夹名称")?;
        let parent_dir = resolve_safe_subdir(Path::new(&col.path), &clean_parent)?;
        if !parent_dir.is_dir() {
            return Err("上级目录不存在".into());
        }
        let target = parent_dir.join(&segment);
        fs::create_dir(&target).map_err(|error| {
            if error.kind() == std::io::ErrorKind::AlreadyExists {
                "该目录下已存在同名文件夹".to_string()
            } else {
                format!("无法创建子文件夹：{error}")
            }
        })?;
        self.detail(id)
    }

    /// 删除合辑内的子文件夹；非空文件夹（含视频）必须显式传入 delete_non_empty=true 才允许删除。
    fn delete_folder(&self, id: &str, folder_rel_path: &str, delete_non_empty: bool) -> Result<CollectionDetail, String> {
        let mut index = self.index()?;
        let col_idx = index
            .collections
            .iter()
            .position(|c| c.id == id)
            .ok_or("合辑不存在")?;
        let col_path = index.collections[col_idx].path.clone();
        let root = Path::new(&col_path);
        let clean = normalize_rel_path(folder_rel_path)?;
        if clean.is_empty() {
            return Err("不能删除合辑根目录，如需移除整个合辑请使用顶栏移除合辑按钮".into());
        }
        let target = resolve_safe_subdir(root, &clean)?;
        if !target.is_dir() {
            return Err("要删除的子文件夹不存在".into());
        }

        // 统计目录内是否有真实视频文件（忽略 .DS_Store 等隐藏系统文件）
        let mut inside_videos = Vec::new();
        let empty_map = HashMap::new();
        scan_videos_recursive(root, &target, 0, &empty_map, &mut inside_videos);
        if !inside_videos.is_empty() && !delete_non_empty {
            return Err(format!("该文件夹内还包含 {} 段视频，请先移走视频或勾选确认永久删除", inside_videos.len()));
        }

        fs::remove_dir_all(&target).map_err(|error| format!("删除子文件夹失败：{error}"))?;

        // 清理该目录下对应的手机元数据记录
        let prefix = format!("{clean}/");
        let mut meta = load_phone_metadata(root);
        let before_len = meta.items.len();
        meta.items.retain(|item| !item.rel_path.starts_with(&prefix));
        if meta.items.len() != before_len {
            let _ = save_phone_metadata(root, &meta);
        }

        // 若该文件夹或其子目录是当前默认接收目录，平滑回退到上级目录或根目录
        let current_recv = index.collections[col_idx].receive_folder_rel_path.clone();
        if current_recv == clean || current_recv.starts_with(&prefix) {
            let parent_rel = clean
                .rsplit_once('/')
                .map(|(p, _)| p.to_string())
                .unwrap_or_default();
            index.collections[col_idx].receive_folder_rel_path = if !parent_rel.is_empty() && root.join(&parent_rel).is_dir() {
                parent_rel
            } else if root.join("素材").is_dir() {
                "素材".into()
            } else {
                String::new()
            };
            write_json(&self.index_path, &index)?;
        }

        self.detail(id)
    }

    fn move_file(&self, id: &str, source_rel_path: &str, target_folder_rel_path: &str) -> Result<CollectionDetail, String> {
        let col = self.collection_ref(id)?;
        let root = Path::new(&col.path);
        let src_rel = normalize_rel_path(source_rel_path)?;
        if src_rel.is_empty() {
            return Err("源文件路径无效".into());
        }
        let dst_folder_rel = normalize_rel_path(target_folder_rel_path)?;
        let src_abs = resolve_safe_subdir(root, &src_rel)?;
        let dst_dir = resolve_safe_subdir(root, &dst_folder_rel)?;
        if !src_abs.is_file() {
            return Err("源文件不存在或已被移动".into());
        }
        if !dst_dir.is_dir() {
            return Err("目标子目录不存在".into());
        }
        let file_name = src_abs
            .file_name()
            .and_then(|v| v.to_str())
            .ok_or("文件名无效")?
            .to_string();
        let new_rel = if dst_folder_rel.is_empty() {
            file_name.clone()
        } else {
            format!("{dst_folder_rel}/{file_name}")
        };
        if new_rel == src_rel {
            return self.detail(id);
        }
        let dst_abs = dst_dir.join(&file_name);
        if dst_abs.exists() {
            return Err(format!("目标目录已存在同名文件「{file_name}」，未覆盖"));
        }
        let old_identity = file_identity(&src_abs).ok();
        fs::rename(&src_abs, &dst_abs).map_err(|error| format!("移动文件失败：{error}"))?;
        // 同步搬移本地缩略图缓存，避免移动后缩略图短暂闪烁重算。
        if let Some((old_size, old_mod)) = old_identity {
            if let Ok((new_size, new_mod)) = file_identity(&dst_abs) {
                let previews = root.join(".leapcam/previews");
                let old_cache = previews.join(local_preview_file_name(&src_rel, old_size, old_mod));
                let new_cache = previews.join(local_preview_file_name(&new_rel, new_size, new_mod));
                if old_cache.is_file() && !new_cache.exists() {
                    let _ = fs::rename(old_cache, new_cache);
                }
            }
        }
        // 若该视频有手机标记元数据，同步更新相对路径以保持标记不丢失。
        let mut meta = load_phone_metadata(root);
        let mut changed = false;
        for item in &mut meta.items {
            if item.rel_path == src_rel {
                item.rel_path = new_rel.clone();
                changed = true;
            }
        }
        if changed {
            save_phone_metadata(root, &meta)?;
        }
        self.detail(id)
    }

    fn move_files(
        &self,
        id: &str,
        source_rel_paths: &[String],
        target_folder_rel_path: &str,
    ) -> Result<(CollectionDetail, usize), String> {
        let mut moved = 0usize;
        for rel in source_rel_paths {
            let clean = normalize_rel_path(rel)?;
            let dst_folder = normalize_rel_path(target_folder_rel_path)?;
            let parent = clean.rsplit_once('/').map(|(p, _)| p).unwrap_or("");
            if parent == dst_folder {
                continue;
            }
            self.move_file(id, &clean, &dst_folder)?;
            moved += 1;
        }
        Ok((self.detail(id)?, moved))
    }

    /// 将电脑其他位置的视频文件真实移动到当前合辑指定子目录：
    /// 同盘使用原子 rename，跨盘先复制校验字节数后再删除原文件，遇同名自动生成不冲突文件名。
    fn move_local_videos(
        &self,
        id: &str,
        target_folder_rel_path: &str,
        source_paths: &[String],
    ) -> Result<MoveLocalResult, String> {
        let col = self.collection_ref(id)?;
        let root = fs::canonicalize(&col.path).map_err(|error| format!("合辑目录不可用：{error}"))?;
        let dst_folder_rel = normalize_rel_path(target_folder_rel_path)?;
        let dst_dir = resolve_safe_subdir(&root, &dst_folder_rel)?;
        if !dst_dir.is_dir() {
            return Err("目标子目录不存在".into());
        }
        let dst_dir_canon = fs::canonicalize(&dst_dir).map_err(|error| error.to_string())?;
        let mut moved_count = 0usize;
        let mut first_rel_path = None;

        for raw in source_paths {
            let src_path = fs::canonicalize(raw).map_err(|error| format!("找不到源文件：{error}"))?;
            let meta = fs::metadata(&src_path).map_err(|error| format!("无法读取源文件：{error}"))?;
            if !meta.is_file() {
                return Err(format!("「{}」不是普通视频文件", src_path.display()));
            }
            if !is_video_path(&src_path) {
                return Err(format!("不支持的视频格式：{}", src_path.display()));
            }
            if src_path.parent().and_then(|p| fs::canonicalize(p).ok()).as_deref() == Some(dst_dir_canon.as_path()) {
                continue;
            }
            let base_name = src_path
                .file_name()
                .and_then(|v| v.to_str())
                .ok_or("源文件名无效")?;
            let final_name = unique_file_name(&dst_dir, base_name)?;
            let dst_abs = dst_dir.join(&final_name);
            move_file_safely(&src_path, &dst_abs, meta.len())?;

            let new_rel = if dst_folder_rel.is_empty() {
                final_name
            } else {
                format!("{dst_folder_rel}/{final_name}")
            };
            if first_rel_path.is_none() {
                first_rel_path = Some(new_rel);
            }
            moved_count += 1;
        }
        let detail = self.detail(id)?;
        Ok(MoveLocalResult {
            detail,
            moved_count,
            first_rel_path,
        })
    }

    fn detail(&self, id: &str) -> Result<CollectionDetail, String> {
        let mut reference = self.collection_ref(id)?;
        let root = Path::new(&reference.path);
        let folders = scan_folders_only(root);
        // 若保存的默认接收子目录不存在，自动落回「素材」或合辑根目录（不改用户文件）。
        if !reference.receive_folder_rel_path.is_empty()
            && !root.join(&reference.receive_folder_rel_path).is_dir()
        {
            reference.receive_folder_rel_path = if root.join("素材").is_dir() {
                "素材".into()
            } else {
                String::new()
            };
        }
        let phone_meta = load_phone_metadata(root);
        let by_rel: HashMap<&str, &PhoneMetadataRecord> = phone_meta
            .items
            .iter()
            .map(|r| (r.rel_path.as_str(), r))
            .collect();

        let mut videos = Vec::new();
        scan_videos_recursive(root, root, 0, &by_rel, &mut videos);
        videos.sort_by(|a, b| b.modified_at.cmp(&a.modified_at).then_with(|| a.file_name.cmp(&b.file_name)));

        Ok(CollectionDetail {
            reference,
            folders,
            videos,
        })
    }
}

fn is_video_path(path: &Path) -> bool {
    let Some(ext) = path.extension().and_then(|v| v.to_str()) else {
        return false;
    };
    let lower = ext.to_ascii_lowercase();
    VIDEO_EXTENSIONS.contains(&lower.as_str())
}

fn scan_folders_only(root: &Path) -> Vec<StudioFolder> {
    let mut folders = Vec::new();
    collect_folders_recursive(root, root, 0, &mut folders);
    folders.sort_by(|a, b| a.rel_path.cmp(&b.rel_path));
    folders
}

fn collect_folders_recursive(root: &Path, dir: &Path, depth: usize, out: &mut Vec<StudioFolder>) {
    if depth >= MAX_SCAN_DEPTH {
        return;
    }
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    let mut children: Vec<(String, PathBuf)> = entries
        .filter_map(|e| e.ok())
        .filter_map(|entry| {
            let name = entry.file_name().to_string_lossy().into_owned();
            if name.starts_with('.') {
                return None;
            }
            let file_type = entry.file_type().ok()?;
            if file_type.is_symlink() || !file_type.is_dir() {
                return None;
            }
            Some((name, entry.path()))
        })
        .collect();
    children.sort_by(|a, b| a.0.cmp(&b.0));

    for (name, path) in children {
        if let Ok(rel) = path.strip_prefix(root) {
            let rel_path = path_to_unix_rel(rel);
            let parent_rel_path = rel
                .parent()
                .map(path_to_unix_rel)
                .filter(|s| !s.is_empty());
            out.push(StudioFolder {
                rel_path,
                name,
                parent_rel_path,
                depth,
            });
            collect_folders_recursive(root, &path, depth + 1, out);
        }
    }
}

fn scan_videos_recursive(
    root: &Path,
    dir: &Path,
    depth: usize,
    phone_by_rel: &HashMap<&str, &PhoneMetadataRecord>,
    out: &mut Vec<StudioVideoItem>,
) {
    if depth > MAX_SCAN_DEPTH {
        return;
    }
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let name = entry.file_name().to_string_lossy().into_owned();
        if name.starts_with('.') {
            continue;
        }
        let Ok(file_type) = entry.file_type() else {
            continue;
        };
        if file_type.is_symlink() {
            continue;
        }
        let path = entry.path();
        if file_type.is_dir() {
            scan_videos_recursive(root, &path, depth + 1, phone_by_rel, out);
            continue;
        }
        if !file_type.is_file() || !is_video_path(&path) {
            continue;
        }
        let Ok(rel) = path.strip_prefix(root) else {
            continue;
        };
        let rel_path = path_to_unix_rel(rel);
        let folder_rel_path = rel.parent().map(path_to_unix_rel).unwrap_or_default();
        let Ok((file_size, modified_at)) = file_identity(&path) else {
            continue;
        };

        let matched_phone = phone_by_rel
            .get(rel_path.as_str())
            .copied()
            .filter(|record| record.file_size == file_size);

        if let Some(record) = matched_phone {
            let dims = parse_resolution_dimensions(&record.phone.video.resolution);
            let thumbnail_url = read_preview_data_url(root, &record.preview_file)
                .or_else(|| {
                    let cache_name = local_preview_file_name(&rel_path, file_size, modified_at);
                    read_preview_data_url(root, &cache_name)
                });
            out.push(StudioVideoItem {
                id: record.id.clone(),
                rel_path,
                folder_rel_path,
                path: path.to_string_lossy().into_owned(),
                file_name: name,
                origin: "phone".into(),
                file_size,
                modified_at,
                duration: Some(record.phone.video.duration),
                width: dims.map(|d| d.0),
                height: dims.map(|d| d.1),
                fps: Some(record.phone.video.fps as f64),
                thumbnail_url,
                phone: Some(record.phone.clone()),
            });
        } else {
            let cache_name = local_preview_file_name(&rel_path, file_size, modified_at);
            let thumbnail_url = read_preview_data_url(root, &cache_name);
            out.push(StudioVideoItem {
                id: format!("local:{rel_path}"),
                rel_path,
                folder_rel_path,
                path: path.to_string_lossy().into_owned(),
                file_name: name,
                origin: "local".into(),
                file_size,
                modified_at,
                duration: None,
                width: None,
                height: None,
                fps: None,
                thumbnail_url,
                phone: None,
            });
        }
    }
}

fn local_preview_file_name(rel_path: &str, file_size: u64, modified_at: u64) -> String {
    let mut hash: u64 = 0xcbf29ce484222325;
    for byte in format!("{rel_path}|{file_size}|{modified_at}").as_bytes() {
        hash ^= *byte as u64;
        hash = hash.wrapping_mul(0x100000001b3);
    }
    format!("local_{hash:016x}.png")
}

fn read_preview_data_url(root: &Path, preview_file: &str) -> Option<String> {
    if preview_file.is_empty()
        || Path::new(preview_file).file_name().and_then(|v| v.to_str()) != Some(preview_file)
    {
        return None;
    }
    let bytes = fs::read(root.join(".leapcam/previews").join(preview_file)).ok()?;
    let mime = if preview_file.ends_with(".png") {
        "image/png"
    } else {
        "image/jpeg"
    };
    Some(format!("data:{mime};base64,{}", BASE64.encode(bytes)))
}

fn parse_resolution_dimensions(res: &str) -> Option<(u32, u32)> {
    let trimmed = res.trim().to_ascii_lowercase();
    if let Some((w, h)) = trimmed.split_once('x') {
        let width = w.trim().parse::<u32>().ok()?;
        let height = h.trim().parse::<u32>().ok()?;
        if width > 0 && height > 0 {
            return Some((width, height));
        }
    }
    match trimmed.as_str() {
        "4k" | "2160p" => Some((3840, 2160)),
        "1080p" => Some((1920, 1080)),
        "720p" => Some((1280, 720)),
        _ => None,
    }
}

fn load_phone_metadata(root: &Path) -> PhoneMetadataFile {
    let meta_path = root.join(".leapcam/phone-metadata.json");
    if let Ok(bytes) = fs::read(&meta_path) {
        if let Ok(file) = serde_json::from_slice::<PhoneMetadataFile>(&bytes) {
            if file.schema_version == PHONE_META_VERSION {
                return file;
            }
        }
    }
    // 平滑兼容旧版 `.leapcam/collection.json` 中的手机接收记录，忽略旧外部引用。
    let legacy_path = root.join(".leapcam/collection.json");
    if let Ok(bytes) = fs::read(&legacy_path) {
        if let Ok(legacy) = serde_json::from_slice::<LegacyCollectionFile>(&bytes) {
            let root_canon = fs::canonicalize(root).unwrap_or_else(|_| root.to_path_buf());
            let items = legacy
                .sources
                .into_iter()
                .filter(|s| s.origin == "phone")
                .filter_map(|s| {
                    let phone = s.phone?;
                    let abs = PathBuf::from(&s.path);
                    let rel = abs
                        .strip_prefix(root)
                        .or_else(|_| abs.strip_prefix(&root_canon))
                        .ok()?;
                    Some(PhoneMetadataRecord {
                        id: s.id,
                        rel_path: path_to_unix_rel(rel),
                        file_size: s.file_size,
                        modified_at: s.modified_at,
                        preview_file: s.preview_file,
                        phone: PhoneSource {
                            device_id: phone.device_id,
                            device_name: "iPhone".into(),
                            video: phone.video,
                        },
                    })
                })
                .collect();
            return PhoneMetadataFile {
                schema_version: PHONE_META_VERSION,
                items,
            };
        }
    }
    PhoneMetadataFile {
        schema_version: PHONE_META_VERSION,
        items: Vec::new(),
    }
}

fn save_phone_metadata(root: &Path, file: &PhoneMetadataFile) -> Result<(), String> {
    write_json(&root.join(".leapcam/phone-metadata.json"), file)
}

fn path_to_unix_rel(rel: &Path) -> String {
    rel.components()
        .filter_map(|c| match c {
            Component::Normal(v) => Some(v.to_string_lossy().into_owned()),
            _ => None,
        })
        .collect::<Vec<_>>()
        .join("/")
}

/// 校验相对路径：允许空字符串（合辑根目录），禁止 `..`、绝对路径或 `.` 开头隐藏目录。
pub(crate) fn normalize_rel_path(raw: &str) -> Result<String, String> {
    let trimmed = raw.trim().trim_matches('/');
    if trimmed.is_empty() {
        return Ok(String::new());
    }
    let mut parts = Vec::new();
    for segment in trimmed.split(['/', '\\']) {
        if segment.is_empty() || segment == "." || segment == ".." || segment.starts_with('.') {
            return Err("目录相对路径不合法".into());
        }
        parts.push(segment);
    }
    Ok(parts.join("/"))
}

pub(crate) fn resolve_safe_subdir(root: &Path, rel_path: &str) -> Result<PathBuf, String> {
    let clean = normalize_rel_path(rel_path)?;
    if clean.is_empty() {
        return Ok(root.to_path_buf());
    }
    let mut result = root.to_path_buf();
    for part in clean.split('/') {
        result.push(part);
    }
    Ok(result)
}

/// 只接受单层可读名称，限制路径分隔符及 Windows 保留名称。
fn validate_folder_segment(value: &str, label: &str) -> Result<String, String> {
    let name = value.trim();
    let reserved = name.split('.').next().unwrap_or("").to_ascii_uppercase();
    if name.is_empty()
        || name.chars().count() > 80
        || name.starts_with('.')
        || name == "."
        || name == ".."
        || name.ends_with('.')
        || name.chars().any(|c| c.is_control() || "\\/:*?\"<>|".contains(c))
        || ["CON", "PRN", "AUX", "NUL"].contains(&reserved.as_str())
        || (reserved.len() == 4
            && (reserved.starts_with("COM") || reserved.starts_with("LPT"))
            && matches!(reserved.as_bytes()[3], b'1'..=b'9'))
    {
        return Err(format!("请输入 1～80 字的{label}，不能包含路径符号、前导点或系统保留名称"));
    }
    Ok(name.to_string())
}

fn unique_file_name(dir: &Path, original: &str) -> Result<String, String> {
    if !dir.join(original).exists() {
        return Ok(original.to_string());
    }
    let path = Path::new(original);
    let stem = path.file_stem().and_then(|v| v.to_str()).unwrap_or("video");
    let ext = path.extension().and_then(|v| v.to_str()).unwrap_or("mp4");
    for idx in 1..1000 {
        let candidate = format!("{stem} ({idx}).{ext}");
        if !dir.join(&candidate).exists() {
            return Ok(candidate);
        }
    }
    Err("目标目录同名文件过多，请重命名后再试".into())
}

/// 同盘优先原子重命名；跨盘先复制并核验完整字节数后，才删除原位置文件。
fn move_file_safely(src: &Path, dst: &Path, expected_len: u64) -> Result<(), String> {
    if dst.exists() {
        return Err("目标路径已存在同名文件，未覆盖".into());
    }
    match fs::rename(src, dst) {
        Ok(()) => Ok(()),
        Err(_) => {
            let tmp = dst.with_extension(format!("moving.{}.tmp", Uuid::new_v4().simple()));
            let copied = fs::copy(src, &tmp).map_err(|error| {
                let _ = fs::remove_file(&tmp);
                format!("跨盘复制文件失败：{error}")
            })?;
            if copied != expected_len {
                let _ = fs::remove_file(&tmp);
                return Err("跨盘复制后文件长度不一致，已保留原文件".into());
            }
            if let Ok(file) = OpenOptions::new().write(true).open(&tmp) {
                let _ = file.sync_all();
            }
            fs::rename(&tmp, dst).map_err(|error| {
                let _ = fs::remove_file(&tmp);
                format!("无法落盘目标文件，已保留原文件：{error}")
            })?;
            fs::remove_file(src).map_err(|error| {
                format!("视频已完整复制到目标目录，但删除原文件失败（可能为只读磁盘）：{error}")
            })?;
            Ok(())
        }
    }
}

fn milliseconds(value: SystemTime) -> Result<u64, String> {
    Ok(value
        .duration_since(UNIX_EPOCH)
        .map_err(|_| "文件时间无效")?
        .as_millis() as u64)
}

pub(crate) fn file_identity(path: &Path) -> Result<(u64, u64), String> {
    let meta = fs::metadata(path).map_err(|error| format!("无法读取视频文件：{error}"))?;
    if !meta.is_file() {
        return Err("所选路径不是普通视频文件".into());
    }
    Ok((
        meta.len(),
        milliseconds(meta.modified().map_err(|error| error.to_string())?)?,
    ))
}

/// 同目录临时文件写入并刷盘后替换；调用者持有合辑写锁。
pub(crate) fn write_json(path: &Path, value: &impl Serialize) -> Result<(), String> {
    let bytes = serde_json::to_vec_pretty(value).map_err(|error| error.to_string())?;
    let parent = path.parent().ok_or("存储路径无效")?;
    fs::create_dir_all(parent).map_err(|error| error.to_string())?;
    let temporary = path.with_extension("json.tmp");
    let mut output = OpenOptions::new()
        .create(true)
        .truncate(true)
        .write(true)
        .open(&temporary)
        .map_err(|error| format!("无法写入合辑信息：{error}"))?;
    output
        .write_all(&bytes)
        .and_then(|_| output.sync_all())
        .map_err(|error| error.to_string())?;
    drop(output);
    fs::rename(temporary, path).map_err(|error| format!("无法保存合辑信息：{error}"))
}

// =================== 供接收与扫码模块调用的内部辅助接口 ===================

pub(crate) async fn active_collection_target(
    state: &LibraryState,
) -> Result<Option<(CollectionReference, String)>, String> {
    let store = state.store.lock().await;
    let index = store.index()?;
    let Some(active_id) = index.active_collection_id else {
        return Ok(None);
    };
    let Some(col) = index.collections.into_iter().find(|c| c.id == active_id) else {
        return Ok(None);
    };
    if !Path::new(&col.path).is_dir() {
        return Ok(None);
    }
    let rel = resolve_effective_receive_rel(&col);
    Ok(Some((col, rel)))
}

fn resolve_effective_receive_rel(col: &CollectionReference) -> String {
    let root = Path::new(&col.path);
    if !col.receive_folder_rel_path.is_empty() && root.join(&col.receive_folder_rel_path).is_dir() {
        return col.receive_folder_rel_path.clone();
    }
    if root.join("素材").is_dir() {
        return "素材".into();
    }
    String::new()
}

/// 接收前固定原合辑与目标子目录；当前界面切换不会改变该目标绑定。
pub(crate) async fn receive_target(
    state: &LibraryState,
    collection_id: &str,
    folder_rel_path: Option<&str>,
) -> Result<(CollectionReference, String, PathBuf), String> {
    let col = state.store.lock().await.collection_ref(collection_id)?;
    let chosen_rel = match folder_rel_path {
        Some(raw) => normalize_rel_path(raw)?,
        None => resolve_effective_receive_rel(&col),
    };
    let target_dir = resolve_safe_subdir(Path::new(&col.path), &chosen_rel)?;
    if !target_dir.is_dir() {
        return Err("合辑目标接收目录不可用，请检查原目录".into());
    }
    Ok((col, chosen_rel, target_dir))
}

/// 仅复用同一手机、同一视频与同 ETag，且合辑内磁盘文件仍与入库记录一致的来源。
pub(crate) async fn received_source(
    state: &LibraryState,
    target: &CollectionReference,
    device_id: &str,
    video: &crate::TransferVideo,
) -> Result<Option<String>, String> {
    let store = state.store.lock().await;
    let current = store.collection_ref(&target.id)?;
    if current.path != target.path {
        return Err("任务绑定的合辑路径已变化".into());
    }
    let root = Path::new(&current.path);
    let meta = load_phone_metadata(root);
    for record in &meta.items {
        if record.phone.device_id == device_id
            && record.phone.video.id == video.id
            && record.phone.video.etag == video.etag
            && record.phone.video.file_size == video.file_size
        {
            let abs = resolve_safe_subdir(root, &record.rel_path)?;
            if let Ok((len, modified)) = file_identity(&abs) {
                if len == record.file_size && modified == record.modified_at {
                    return Ok(Some(abs.to_string_lossy().into_owned()));
                }
            }
        }
    }
    Ok(None)
}

/// 原片落盘后保存手机提供的媒体信息、预览与精彩标记到 `.leapcam/phone-metadata.json`。
pub(crate) async fn register_received(
    state: &LibraryState,
    target: &CollectionReference,
    device_id: &str,
    device_name: &str,
    video: &crate::TransferVideo,
    path: &Path,
    preview: Option<Vec<u8>>,
) -> Result<(), String> {
    if received_source(state, target, device_id, video).await?.is_some() {
        return Ok(());
    }
    let identity = file_identity(path)?;
    if identity.0 != video.file_size {
        return Err("入库文件长度不一致".into());
    }
    let store = state.store.lock().await;
    let current = store.collection_ref(&target.id)?;
    if current.path != target.path {
        return Err("任务合辑路径已变化".into());
    }
    let root = Path::new(&current.path);
    let rel = path
        .strip_prefix(root)
        .map(path_to_unix_rel)
        .map_err(|_| "接收文件路径不在合辑目录内")?;
    let mut meta = load_phone_metadata(root);
    if meta.items.iter().any(|r| r.rel_path == rel) {
        return Err("此路径已有另一条手机原片记录".into());
    }
    let id = Uuid::new_v4().to_string();
    let preview_file = if let Some(bytes) = preview {
        let file_name = format!("{id}.jpg");
        let previews_dir = root.join(".leapcam/previews");
        fs::create_dir_all(&previews_dir).map_err(|error| error.to_string())?;
        fs::write(previews_dir.join(&file_name), bytes).map_err(|error| error.to_string())?;
        file_name
    } else {
        String::new()
    };
    if file_identity(path)? != identity {
        return Err("接收入库时文件发生变化".into());
    }
    meta.items.push(PhoneMetadataRecord {
        id,
        rel_path: rel,
        file_size: identity.0,
        modified_at: identity.1,
        preview_file,
        phone: PhoneSource {
            device_id: device_id.into(),
            device_name: device_name.into(),
            video: video.clone(),
        },
    });
    save_phone_metadata(root, &meta)
}

/// 返回当前合辑中所有已入库手机视频的 ID（供手机媒体库展示「已在合辑」角标）。
pub(crate) async fn collection_phone_video_ids(
    state: &LibraryState,
    collection_id: &str,
) -> Result<HashSet<String>, String> {
    let store = state.store.lock().await;
    let col = store.collection_ref(collection_id)?;
    let root = Path::new(&col.path);
    let meta = load_phone_metadata(root);
    let mut ids = HashSet::new();
    for item in meta.items {
        if let Ok(abs) = resolve_safe_subdir(root, &item.rel_path) {
            if abs.is_file() {
                ids.insert(item.phone.video.id);
            }
        }
    }
    Ok(ids)
}

// =================== Tauri Commands ===================

#[tauri::command]
pub async fn get_studio_library(state: State<'_, LibraryState>) -> Result<LibraryIndex, String> {
    state.store.lock().await.index()
}

#[tauri::command]
pub async fn set_studio_workspace(
    state: State<'_, LibraryState>,
    path: String,
) -> Result<LibraryIndex, String> {
    state.store.lock().await.set_workspace(&path)
}

#[tauri::command]
pub async fn create_studio_collection(
    state: State<'_, LibraryState>,
    name: String,
) -> Result<LibraryIndex, String> {
    state.store.lock().await.create_collection(&name)
}

#[tauri::command]
pub async fn import_existing_collection(
    state: State<'_, LibraryState>,
    path: String,
) -> Result<LibraryIndex, String> {
    state.store.lock().await.import_existing_collection(&path)
}

#[tauri::command]
pub async fn select_studio_collection(
    state: State<'_, LibraryState>,
    collection_id: String,
) -> Result<LibraryIndex, String> {
    state.store.lock().await.select_collection(&collection_id)
}

#[tauri::command]
pub async fn remove_studio_collection(
    state: State<'_, LibraryState>,
    receive_state: State<'_, crate::receiving::ReceiveState>,
    collection_id: String,
    delete_files: bool,
) -> Result<LibraryIndex, String> {
    if receive_state.is_collection_receiving(&collection_id).await {
        return Err("当前合辑正在接收手机视频，请先停止传输再移除".into());
    }
    state
        .store
        .lock()
        .await
        .remove_collection(&collection_id, delete_files)
}

/// 按需为本地扫描视频生成并缓存缩略图（macOS 使用系统原生 QuickLook，无需随包 ffmpeg）。
#[tauri::command]
pub async fn generate_video_thumbnail(
    state: State<'_, LibraryState>,
    collection_id: String,
    rel_path: String,
) -> Result<Option<String>, String> {
    let (root, abs, cache_file) = {
        let store = state.store.lock().await;
        let col = store.collection_ref(&collection_id)?;
        let root = PathBuf::from(&col.path);
        let clean = normalize_rel_path(&rel_path)?;
        if clean.is_empty() {
            return Ok(None);
        }
        let abs = resolve_safe_subdir(&root, &clean)?;
        if !abs.is_file() || !is_video_path(&abs) {
            return Ok(None);
        }
        let (file_size, modified_at) = file_identity(&abs)?;
        let cache_file = local_preview_file_name(&clean, file_size, modified_at);
        if let Some(cached) = read_preview_data_url(&root, &cache_file) {
            return Ok(Some(cached));
        }
        (root, abs, cache_file)
    };

    #[cfg(target_os = "macos")]
    {
        let tmp_dir = std::env::temp_dir().join(format!("leapcam-ql-{}", Uuid::new_v4().simple()));
        if fs::create_dir_all(&tmp_dir).is_err() {
            return Ok(None);
        }
        let status = tokio::process::Command::new("/usr/bin/qlmanage")
            .args(["-t", "-s", "360", "-o"])
            .arg(&tmp_dir)
            .arg(&abs)
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .status()
            .await;

        let mut png_bytes = None;
        if status.is_ok_and(|s| s.success()) {
            if let Ok(entries) = fs::read_dir(&tmp_dir) {
                for entry in entries.flatten() {
                    let p = entry.path();
                    if p.extension().and_then(|e| e.to_str()) == Some("png") {
                        png_bytes = fs::read(&p).ok();
                        break;
                    }
                }
            }
        }
        let _ = fs::remove_dir_all(&tmp_dir);

        if let Some(bytes) = png_bytes {
            let previews_dir = root.join(".leapcam/previews");
            if fs::create_dir_all(&previews_dir).is_ok() {
                let _ = fs::write(previews_dir.join(&cache_file), &bytes);
            }
            return Ok(Some(format!("data:image/png;base64,{}", BASE64.encode(bytes))));
        }
        Ok(None)
    }

    #[cfg(not(target_os = "macos"))]
    {
        let _ = (root, abs, cache_file);
        Ok(None)
    }
}

#[tauri::command]
pub async fn get_studio_collection(
    state: State<'_, LibraryState>,
    collection_id: String,
) -> Result<CollectionDetail, String> {
    state.store.lock().await.detail(&collection_id)
}

#[tauri::command]
pub async fn set_receive_folder(
    state: State<'_, LibraryState>,
    collection_id: String,
    folder_rel_path: String,
) -> Result<CollectionDetail, String> {
    state
        .store
        .lock()
        .await
        .set_receive_folder(&collection_id, &folder_rel_path)
}

#[tauri::command]
pub async fn create_studio_folder(
    state: State<'_, LibraryState>,
    collection_id: String,
    parent_rel_path: String,
    name: String,
) -> Result<CollectionDetail, String> {
    state
        .store
        .lock()
        .await
        .create_folder(&collection_id, &parent_rel_path, &name)
}

#[tauri::command]
pub async fn delete_studio_folder(
    state: State<'_, LibraryState>,
    receive_state: State<'_, crate::receiving::ReceiveState>,
    collection_id: String,
    folder_rel_path: String,
    delete_non_empty: bool,
) -> Result<CollectionDetail, String> {
    if receive_state.is_collection_receiving(&collection_id).await {
        return Err("当前合辑正在接收手机视频，请先停止传输再删除子文件夹".into());
    }
    state
        .store
        .lock()
        .await
        .delete_folder(&collection_id, &folder_rel_path, delete_non_empty)
}

#[tauri::command]
pub async fn move_studio_file(
    state: State<'_, LibraryState>,
    collection_id: String,
    source_rel_path: String,
    target_folder_rel_path: String,
) -> Result<CollectionDetail, String> {
    state
        .store
        .lock()
        .await
        .move_file(&collection_id, &source_rel_path, &target_folder_rel_path)
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MoveFilesResult {
    pub detail: CollectionDetail,
    pub moved_count: usize,
}

#[tauri::command]
pub async fn move_studio_files(
    state: State<'_, LibraryState>,
    collection_id: String,
    source_rel_paths: Vec<String>,
    target_folder_rel_path: String,
) -> Result<MoveFilesResult, String> {
    let (detail, moved_count) = state.store.lock().await.move_files(
        &collection_id,
        &source_rel_paths,
        &target_folder_rel_path,
    )?;
    Ok(MoveFilesResult {
        detail,
        moved_count,
    })
}

#[tauri::command]
pub async fn move_local_videos_to_collection(
    state: State<'_, LibraryState>,
    collection_id: String,
    target_folder_rel_path: String,
    paths: Vec<String>,
) -> Result<MoveLocalResult, String> {
    state
        .store
        .lock()
        .await
        .move_local_videos(&collection_id, &target_folder_rel_path, &paths)
}

#[tauri::command]
pub async fn prepare_studio_preview(
    app: AppHandle,
    state: State<'_, LibraryState>,
    collection_id: String,
    rel_path: String,
) -> Result<String, String> {
    let col = state.store.lock().await.collection_ref(&collection_id)?;
    let clean = normalize_rel_path(&rel_path)?;
    if clean.is_empty() {
        return Err("视频路径无效".into());
    }
    let abs = resolve_safe_subdir(Path::new(&col.path), &clean)?;
    if !abs.is_file() || !is_video_path(&abs) {
        return Err("视频文件不存在或已被移除，请刷新目录".into());
    }
    app.asset_protocol_scope()
        .allow_file(&abs)
        .map_err(|error| error.to_string())?;
    Ok(abs.to_string_lossy().into_owned())
}

#[tauri::command]
pub async fn reveal_studio_path(
    state: State<'_, LibraryState>,
    collection_id: String,
    rel_path: Option<String>,
) -> Result<(), String> {
    let col = state.store.lock().await.collection_ref(&collection_id)?;
    let root = Path::new(&col.path);
    let (target, is_file) = if let Some(rel) = rel_path.as_deref().filter(|s| !s.is_empty()) {
        let abs = resolve_safe_subdir(root, rel)?;
        let is_file = abs.is_file();
        (abs, is_file)
    } else {
        (root.to_path_buf(), false)
    };
    if !target.exists() {
        return Err("目录或视频文件已不存在，请刷新目录".into());
    }
    #[cfg(target_os = "macos")]
    let result = {
        let mut command = tokio::process::Command::new("/usr/bin/open");
        if is_file {
            command.arg("-R");
        }
        command.arg(&target).status().await
    };
    #[cfg(target_os = "windows")]
    let result = {
        let path_str = target.to_string_lossy().into_owned();
        let argument = if is_file {
            format!("/select,{path_str}")
        } else {
            path_str
        };
        tokio::process::Command::new("explorer.exe")
            .arg(argument)
            .status()
            .await
    };
    #[cfg(not(any(target_os = "macos", target_os = "windows")))]
    return Err("当前平台不支持打开文件管理器".into());
    #[cfg(any(target_os = "macos", target_os = "windows"))]
    if result.map_err(|error| error.to_string())?.success() {
        Ok(())
    } else {
        Err("无法打开文件管理器".into())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_fixture() -> (LibraryStore, PathBuf) {
        let root = std::env::temp_dir()
            .join("leapcam-studio-tests")
            .join(Uuid::new_v4().to_string());
        fs::create_dir_all(&root).unwrap();
        (
            LibraryStore {
                index_path: root.join("app/studio-library.json"),
            },
            root,
        )
    }

    fn sample_video(id: &str, file_name: &str, file_size: u64) -> crate::TransferVideo {
        crate::TransferVideo {
            id: id.into(),
            file_name: file_name.into(),
            created_at: "2026-12-14T10:00:00Z".into(),
            duration: 24.0,
            file_size,
            resolution: "1080p".into(),
            fps: 60,
            pre_record_duration: 5.0,
            markers: vec![crate::TransferMarker {
                id: Uuid::new_v4().to_string(),
                offset: 5.0,
                created_at: "2026-12-14T10:00:05Z".into(),
            }],
            etag: "\"etag-1\"".into(),
            thumbnail_path: None,
            download_path: format!("/api/v2/videos/{id}/file"),
        }
    }

    #[test]
    fn collections_own_independent_folder_trees_and_auto_scan_videos() {
        let (store, root) = temp_fixture();
        let ws = root.join("ws");
        fs::create_dir_all(&ws).unwrap();
        store.set_workspace(ws.to_str().unwrap()).unwrap();
        let idx1 = store.create_collection("合辑A").unwrap();
        let col_a = idx1.collections[0].id.clone();
        let idx2 = store.create_collection("合辑B").unwrap();
        let col_b = idx2.collections[0].id.clone();

        store.create_folder(&col_a, "素材", "机位1").unwrap();
        fs::write(ws.join("合辑A/素材/机位1/clip_a.mp4"), b"video-a").unwrap();
        fs::write(ws.join("合辑B/成片/final_b.mov"), b"video-b").unwrap();

        let detail_a = store.detail(&col_a).unwrap();
        let detail_b = store.detail(&col_b).unwrap();
        assert!(detail_a.folders.iter().any(|f| f.rel_path == "素材/机位1"));
        assert!(!detail_b.folders.iter().any(|f| f.rel_path == "素材/机位1"));
        assert_eq!(detail_a.videos.len(), 1);
        assert_eq!(detail_a.videos[0].rel_path, "素材/机位1/clip_a.mp4");
        assert_eq!(detail_b.videos.len(), 1);
        assert_eq!(detail_b.videos[0].rel_path, "成片/final_b.mov");
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn import_existing_collection_preserves_folders_without_creating_defaults() {
        let (store, root) = temp_fixture();
        let existing = root.join("2026秋季杯赛");
        fs::create_dir_all(existing.join("上半场")).unwrap();
        fs::create_dir_all(existing.join("下半场")).unwrap();
        fs::write(existing.join("上半场/match1.mp4"), b"abc").unwrap();

        let index = store.import_existing_collection(existing.to_str().unwrap()).unwrap();
        assert_eq!(index.collections.len(), 1);
        assert!(!existing.join("素材").exists());
        assert!(!existing.join("成片").exists());
        let detail = store.detail(&index.collections[0].id).unwrap();
        assert_eq!(detail.folders.len(), 2);
        assert_eq!(detail.videos.len(), 1);
        assert_eq!(detail.videos[0].folder_rel_path, "上半场");

        // 重复导入同一目录不产生重复条目。
        let again = store.import_existing_collection(existing.to_str().unwrap()).unwrap();
        assert_eq!(again.collections.len(), 1);
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn move_local_videos_handles_same_name_without_overwriting() {
        let (store, root) = temp_fixture();
        let ws = root.join("ws");
        let ext = root.join("external");
        fs::create_dir_all(&ws).unwrap();
        fs::create_dir_all(&ext).unwrap();
        store.set_workspace(ws.to_str().unwrap()).unwrap();
        let col_id = store.create_collection("比赛").unwrap().collections[0].id.clone();

        fs::write(ws.join("比赛/素材/cam.mp4"), b"existing").unwrap();
        let incoming = ext.join("cam.mp4");
        fs::write(&incoming, b"incoming-new").unwrap();

        let res = store
            .move_local_videos(&col_id, "素材", &[incoming.to_string_lossy().into_owned()])
            .unwrap();
        assert_eq!(res.moved_count, 1);
        assert!(!incoming.exists());
        assert_eq!(fs::read(ws.join("比赛/素材/cam.mp4")).unwrap(), b"existing");
        assert_eq!(fs::read(ws.join("比赛/素材/cam (1).mp4")).unwrap(), b"incoming-new");
        let _ = fs::remove_dir_all(&root);
    }

    #[tokio::test]
    async fn phone_markers_follow_file_move_and_support_reuse() {
        let (store, root) = temp_fixture();
        let ws = root.join("ws");
        fs::create_dir_all(&ws).unwrap();
        store.set_workspace(ws.to_str().unwrap()).unwrap();
        let idx = store.create_collection("联赛").unwrap();
        let target = idx.collections[0].clone();
        store.create_folder(&target.id, "素材", "机位1").unwrap();
        store.create_folder(&target.id, "素材", "机位2").unwrap();

        let state = LibraryState::new(store.index_path.clone());
        let path = Path::new(&target.path).join("素材/机位1/clip.mov");
        fs::write(&path, b"12345").unwrap();
        let vid = sample_video(&Uuid::new_v4().to_string(), "clip.mov", 5);
        register_received(&state, &target, "phone-1", "Crimey", &vid, &path, None)
            .await
            .unwrap();

        assert!(received_source(&state, &target, "phone-1", &vid).await.unwrap().is_some());

        // 移动到机位2后标记依然保留且仍可复用识别。
        let moved = state
            .store
            .lock()
            .await
            .move_file(&target.id, "素材/机位1/clip.mov", "素材/机位2")
            .unwrap();
        assert_eq!(moved.videos.len(), 1);
        assert_eq!(moved.videos[0].rel_path, "素材/机位2/clip.mov");
        assert_eq!(moved.videos[0].origin, "phone");
        assert_eq!(moved.videos[0].phone.as_ref().unwrap().video.markers[0].offset, 5.0);
        assert!(received_source(&state, &target, "phone-1", &vid).await.unwrap().is_some());
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn remove_collection_keeps_or_deletes_disk_files_explicitly() {
        let (store, root) = temp_fixture();
        let ws = root.join("ws");
        fs::create_dir_all(&ws).unwrap();
        store.set_workspace(ws.to_str().unwrap()).unwrap();
        let col_keep = store.create_collection("保留磁盘").unwrap().collections[0].id.clone();
        let col_del = store.create_collection("删除磁盘").unwrap().collections[0].id.clone();
        fs::write(ws.join("保留磁盘/素材/a.mp4"), b"keep").unwrap();
        fs::write(ws.join("删除磁盘/素材/b.mp4"), b"drop").unwrap();

        let after_keep = store.remove_collection(&col_keep, false).unwrap();
        assert_eq!(after_keep.collections.len(), 1);
        assert!(ws.join("保留磁盘/素材/a.mp4").is_file());

        let after_del = store.remove_collection(&col_del, true).unwrap();
        assert!(after_del.collections.is_empty());
        assert!(!ws.join("删除磁盘").exists());
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn delete_folder_guards_non_empty_and_resets_receive_folder() {
        let (store, root) = temp_fixture();
        let ws = root.join("ws");
        fs::create_dir_all(&ws).unwrap();
        store.set_workspace(ws.to_str().unwrap()).unwrap();
        let col_id = store.create_collection("赛事").unwrap().collections[0].id.clone();
        store.create_folder(&col_id, "素材", "机位2").unwrap();
        store.set_receive_folder(&col_id, "素材/机位2").unwrap();
        fs::write(ws.join("赛事/素材/机位2/demo.mp4"), b"video").unwrap();

        // 默认拦截非空文件夹删除
        assert!(store.delete_folder(&col_id, "素材/机位2", false).is_err());
        assert!(ws.join("赛事/素材/机位2/demo.mp4").is_file());

        // 显式允许后删除，且默认接收目录自动回退到上级「素材」
        let after = store.delete_folder(&col_id, "素材/机位2", true).unwrap();
        assert!(!ws.join("赛事/素材/机位2").exists());
        assert_eq!(after.reference.receive_folder_rel_path, "素材");
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn move_files_batch_relocates_multiple_videos() {
        let (store, root) = temp_fixture();
        let ws = root.join("ws");
        fs::create_dir_all(&ws).unwrap();
        store.set_workspace(ws.to_str().unwrap()).unwrap();
        let col_id = store.create_collection("批移").unwrap().collections[0].id.clone();
        store.create_folder(&col_id, "素材", "机位1").unwrap();
        fs::write(ws.join("批移/素材/a.mp4"), b"a").unwrap();
        fs::write(ws.join("批移/素材/b.mp4"), b"b").unwrap();

        let (detail, moved) = store
            .move_files(&col_id, &["素材/a.mp4".into(), "素材/b.mp4".into()], "素材/机位1")
            .unwrap();
        assert_eq!(moved, 2);
        assert_eq!(detail.videos.len(), 2);
        assert!(detail.videos.iter().all(|v| v.folder_rel_path == "素材/机位1"));
        let _ = fs::remove_dir_all(&root);
    }
}
