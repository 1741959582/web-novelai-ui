use base64::Engine;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::cell::Cell;
use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard};
use tauri::AppHandle;
use tauri_plugin_dialog::DialogExt;
use uuid::Uuid;

static PERSIST_MUTEX: Mutex<()> = Mutex::new(());

thread_local! {
    static PERSIST_DEPTH: Cell<u32> = const { Cell::new(0) };
}

struct PersistGuard {
    _guard: Option<MutexGuard<'static, ()>>,
}

impl Drop for PersistGuard {
    fn drop(&mut self) {
        PERSIST_DEPTH.with(|depth| depth.set(depth.get().saturating_sub(1)));
    }
}

fn lock_persist() -> PersistGuard {
    let depth = PERSIST_DEPTH.with(|depth| depth.get());
    if depth > 0 {
        PERSIST_DEPTH.with(|depth| depth.set(depth.get() + 1));
        return PersistGuard { _guard: None };
    }
    let guard = PERSIST_MUTEX
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    PERSIST_DEPTH.with(|depth| depth.set(1));
    PersistGuard { _guard: Some(guard) }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct AppSettings {
    pub has_onboarded: bool,
    pub output_dir: String,
    pub api_base_url: String,
    pub image_base_url: String,
    pub allow_custom_endpoint: bool,
    pub allow_custom_endpoint_fallback: bool,
    pub proxy_url: String,
    pub keep_image_metadata: bool,
    pub theme: String,
    #[serde(default)]
    pub token: String,
    #[serde(default = "default_true")]
    pub stream_preview_enabled: bool,
    #[serde(default)]
    pub huggingface_token: String,
    #[serde(default)]
    pub reapi_token: String,
    #[serde(default)]
    pub local_cl_tagger_enabled: bool,
    #[serde(default = "default_cl_threshold")]
    pub local_cl_tagger_threshold: f64,
    /// 摸鱼：进页不展示图，生成结果收起，点一下才显示。
    #[serde(default)]
    pub stealth_mode: bool,
}

fn default_true() -> bool {
    true
}

fn default_cl_threshold() -> f64 {
    0.55
}

fn keep_secret(incoming: &str, stored: &str) -> String {
    let incoming = incoming.trim();
    if incoming.is_empty() || incoming.eq_ignore_ascii_case("configured") {
        stored.to_string()
    } else {
        incoming.to_string()
    }
}

fn mask_secret(value: &str) -> String {
    if value.trim().is_empty() {
        String::new()
    } else {
        "configured".into()
    }
}

impl Default for AppSettings {
    fn default() -> Self {
        Self {
            has_onboarded: false,
            output_dir: String::new(),
            api_base_url: "https://image.novelai.net".into(),
            image_base_url: "https://image.novelai.net".into(),
            allow_custom_endpoint: false,
            allow_custom_endpoint_fallback: false,
            proxy_url: String::new(),
            keep_image_metadata: true,
            theme: "dark".into(),
            token: String::new(),
            stream_preview_enabled: true,
            huggingface_token: String::new(),
            reapi_token: String::new(),
            local_cl_tagger_enabled: false,
            local_cl_tagger_threshold: 0.55,
            stealth_mode: false,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OpusGenerationUsage {
    pub percent: f64,
    pub is_negative: bool,
    pub time_until_next_percent: f64,
    /// Live remaining V5 images. Official API only gives integer percent;
    /// sharednai5 tracks this per generation (~17 images per 1%).
    #[serde(default)]
    pub remaining_images: f64,
    #[serde(default)]
    pub max_images: f64,
    #[serde(default)]
    pub daily_refill_images: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AccountSummary {
    pub has_token: bool,
    pub tier_name: String,
    pub tier_level: Option<i32>,
    pub anlas_balance: Option<i64>,
    pub expires_at: Option<String>,
    pub has_active_subscription: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub opus_usage: Option<OpusGenerationUsage>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub opus_usage_updated_at: Option<i64>,
}

impl Default for AccountSummary {
    fn default() -> Self {
        Self {
            has_token: false,
            tier_name: "未知".into(),
            tier_level: None,
            anlas_balance: None,
            expires_at: None,
            has_active_subscription: false,
            opus_usage: None,
            opus_usage_updated_at: None,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HistoryItem {
    pub id: String,
    pub path: String,
    pub created_at: String,
    pub model: String,
    pub prompt: String,
    pub negative_prompt: String,
    pub seed: u32,
    pub width: u32,
    pub height: u32,
    pub steps: u32,
    pub sampler: String,
    pub kind: String,
    #[serde(default)]
    pub session_id: String,
    #[serde(default)]
    pub group_id: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HistoryGroup {
    pub id: String,
    pub name: String,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SessionRecord {
    pub id: String,
    pub saved_at: String,
    pub image_count: u32,
    pub thumbnail_path: String,
    #[serde(default)]
    pub params: Value,
    #[serde(default)]
    pub characters: Value,
    #[serde(default)]
    pub i2i_strength: f64,
    #[serde(default = "default_batch")]
    pub batch_count: u32,
    #[serde(default)]
    pub image_ids: Vec<String>,
    #[serde(default)]
    pub image_paths: Vec<String>,
}

fn default_batch() -> u32 {
    1
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SessionUpsert {
    pub id: Option<String>,
    pub params: Value,
    pub characters: Value,
    pub i2i_strength: f64,
    pub batch_count: u32,
    pub image_ids: Vec<String>,
    pub image_paths: Vec<String>,
    pub thumbnail_path: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
struct PersistFile {
    settings: AppSettings,
    account: AccountSummary,
    history: Vec<HistoryItem>,
    #[serde(default)]
    history_groups: Vec<HistoryGroup>,
    #[serde(default)]
    sessions: Vec<SessionRecord>,
    #[serde(default)]
    current_session_id: Option<String>,
}

pub fn data_dir() -> Result<PathBuf, String> {
    let base = dirs::data_dir().ok_or("无法定位用户数据目录")?;
    let dir = base.join("langbai-novelai-studio");
    fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    Ok(dir)
}

fn persist_path() -> Result<PathBuf, String> {
    Ok(data_dir()?.join("state.json"))
}

fn load_file() -> PersistFile {
    persist_path()
        .ok()
        .and_then(|p| fs::read_to_string(p).ok())
        .and_then(|t| serde_json::from_str(&t).ok())
        .unwrap_or_default()
}

fn would_wipe_library(disk: &PersistFile, next: &PersistFile) -> bool {
    if disk.history.len() >= 10 && next.history.is_empty() {
        return true;
    }
    !disk.sessions.is_empty()
        && next.sessions.is_empty()
        && next.history.len() + 20 < disk.history.len()
}

fn save_file(data: &PersistFile) -> Result<(), String> {
    let path = persist_path()?;
    if path.exists() {
        let existing_text = fs::read_to_string(&path)
            .map_err(|e| format!("读不到现有存档，已停止写入：{e}"))?;
        match serde_json::from_str::<PersistFile>(&existing_text) {
            Ok(disk) => {
                if would_wipe_library(&disk, data) {
                    let _ = fs::copy(&path, path.with_file_name("state.json.bak"));
                    return Err("这次写入会把本地会话和历史清空，已取消，原文件还在。".into());
                }
                let _ = fs::copy(&path, path.with_file_name("state.json.bak"));
            }
            Err(err) => {
                let _ = fs::copy(&path, path.with_file_name("state.json.broken"));
                return Err(format!(
                    "存档文件损坏，已保留原文件并复制为 state.json.broken，没有覆盖：{err}"
                ));
            }
        }
    }
    let body = serde_json::to_string_pretty(data).map_err(|e| e.to_string())?;
    let tmp = path.with_file_name(format!(
        "state.{}.{}.json.tmp",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_millis())
            .unwrap_or(0)
    ));
    fs::write(&tmp, body).map_err(|e| e.to_string())?;
    if let Err(err) = fs::rename(&tmp, &path) {
        let _ = fs::remove_file(&tmp);
        return Err(err.to_string());
    }
    Ok(())
}

pub fn load_settings() -> AppSettings {
    let _persist = lock_persist();
    let mut data = load_file();
    if !data.settings.has_onboarded
        && (!data.settings.token.is_empty() || data.account.has_token || !data.history.is_empty())
    {
        data.settings.has_onboarded = true;
        let _ = save_file(&data);
    }
    data.settings
}

pub fn save_settings(mut next: AppSettings) -> Result<AppSettings, String> {
    let _persist = lock_persist();
    let mut data = load_file();
    next.token = keep_secret(&next.token, &data.settings.token);
    next.huggingface_token = keep_secret(&next.huggingface_token, &data.settings.huggingface_token);
    next.reapi_token = keep_secret(&next.reapi_token, &data.settings.reapi_token);
    next.local_cl_tagger_threshold = if next.local_cl_tagger_threshold <= 0.0 {
        0.55
    } else {
        next.local_cl_tagger_threshold.clamp(0.01, 0.99)
    };
    if next.local_cl_tagger_enabled && !data.settings.local_cl_tagger_enabled {
        let gpu = crate::gpu::detect();
        if !gpu.usable {
            return Err(gpu.reason);
        }
    }
    data.settings = next.clone();
    save_file(&data)?;
    Ok(public_settings(next))
}

pub fn public_settings(mut settings: AppSettings) -> AppSettings {
    settings.token = mask_secret(&settings.token);
    settings.huggingface_token = mask_secret(&settings.huggingface_token);
    settings.reapi_token = mask_secret(&settings.reapi_token);
    settings
}

pub fn get_reapi_token() -> String {
    let token = load_file().settings.reapi_token.trim().to_string();
    if token.eq_ignore_ascii_case("configured") {
        String::new()
    } else {
        token
    }
}

pub fn get_huggingface_token() -> String {
    let token = load_file().settings.huggingface_token.trim().to_string();
    if token.eq_ignore_ascii_case("configured") {
        String::new()
    } else {
        token
    }
}

pub fn get_token() -> String {
    let token = load_file().settings.token.trim().to_string();
    if token.eq_ignore_ascii_case("configured") {
        String::new()
    } else {
        token
    }
}

pub fn set_token(token: String) -> Result<(), String> {
    let _persist = lock_persist();
    let mut data = load_file();
    data.settings.token = token;
    data.account.has_token = true;
    save_file(&data)
}

pub fn set_account(account: AccountSummary) -> Result<(), String> {
    let _persist = lock_persist();
    let mut data = load_file();
    data.account = account;
    save_file(&data)
}

pub fn get_account() -> AccountSummary {
    let mut acc = load_file().account;
    acc.has_token = !get_token().is_empty();
    if let Some(usage) = acc.opus_usage.as_mut() {
        if usage.max_images <= 0.0 {
            usage.max_images = 1700.0;
        }
        if usage.daily_refill_images <= 0.0 && usage.time_until_next_percent > 0.0 {
            usage.daily_refill_images = (17.0 * (86_400.0 / usage.time_until_next_percent)).round();
        }
        if usage.remaining_images <= 0.0 && usage.percent > 0.0 && !usage.is_negative {
            usage.remaining_images = (17.0 * usage.percent.clamp(0.0, 100.0)).round();
        }
    }
    acc
}

fn output_dir_from(settings: &AppSettings) -> PathBuf {
    if !settings.output_dir.trim().is_empty() {
        return PathBuf::from(settings.output_dir.trim());
    }
    dirs::picture_dir()
        .unwrap_or_else(|| data_dir().unwrap_or_else(|_| PathBuf::from(".")))
        .join("Langbai NovelAI")
}

pub fn default_output_dir() -> PathBuf {
    output_dir_from(&load_settings())
}

pub fn add_history(item: HistoryItem) -> Result<(), String> {
    let _persist = lock_persist();
    let mut data = load_file();
    data.history.insert(0, item);
    if data.history.len() > 500 {
        data.history.truncate(500);
    }
    save_file(&data)
}

pub fn list_history() -> Vec<HistoryItem> {
    let _persist = lock_persist();
    let mut data = load_file();
    if repair_history_files(&mut data) {
        let _ = save_file(&data);
    }
    data.history
}

pub fn delete_history(id: &str) -> Result<(), String> {
    let _persist = lock_persist();
    let mut data = load_file();
    if let Some(item) = data.history.iter().find(|h| h.id == id) {
        let path = PathBuf::from(&item.path);
        if managed_image(&path) {
            let _ = fs::remove_file(path);
        }
    }
    data.history.retain(|h| h.id != id);
    save_file(&data)
}

fn managed_image(path: &Path) -> bool {
    let Ok(path) = path.canonicalize() else {
        return false;
    };
    let output = default_output_dir();
    if output.canonicalize().ok().is_some_and(|dir| path.starts_with(dir)) {
        return true;
    }
    data_dir()
        .ok()
        .and_then(|dir| dir.canonicalize().ok())
        .is_some_and(|dir| path.starts_with(&dir))
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct HistoryFolderImport {
    pub imported: u32,
    pub skipped: u32,
    pub already: u32,
    pub scanned: u32,
    pub cancelled: bool,
}

fn png_pixel_size(bytes: &[u8]) -> Option<(u32, u32)> {
    if bytes.len() < 24 || &bytes[..8] != b"\x89PNG\r\n\x1a\n" || &bytes[12..16] != b"IHDR" {
        return None;
    }
    let width = u32::from_be_bytes(bytes[16..20].try_into().ok()?);
    let height = u32::from_be_bytes(bytes[20..24].try_into().ok()?);
    if width == 0 || height == 0 {
        None
    } else {
        Some((width, height))
    }
}

fn collect_pngs(dir: &Path, out: &mut Vec<PathBuf>, depth: u32) {
    if depth > 8 || out.len() >= 4000 {
        return;
    }
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            collect_pngs(&path, out, depth + 1);
            continue;
        }
        let png = path
            .extension()
            .and_then(|ext| ext.to_str())
            .is_some_and(|ext| ext.eq_ignore_ascii_case("png"));
        if png {
            out.push(path);
        }
    }
}

fn same_history_path(stored: &str, path: &Path) -> bool {
    let stored_path = Path::new(stored);
    stored_path == path
        || stored_path
            .to_string_lossy()
            .eq_ignore_ascii_case(&path.to_string_lossy())
}

fn import_folder_metadata(dir: &Path, group_id: &str) -> Result<HistoryFolderImport, String> {
    let _persist = lock_persist();
    let mut files = Vec::new();
    collect_pngs(dir, &mut files, 0);
    files.sort_by(|a, b| {
        let am = fs::metadata(a).and_then(|meta| meta.modified()).ok();
        let bm = fs::metadata(b).and_then(|meta| meta.modified()).ok();
        bm.cmp(&am)
    });
    let mut data = load_file();
    let group_id = if data.history_groups.iter().any(|group| group.id == group_id) {
        group_id.to_string()
    } else {
        String::new()
    };
    let mut imported = 0u32;
    let mut skipped = 0u32;
    let mut already = 0u32;
    let scanned = files.len() as u32;
    let now = chrono::Local::now().to_rfc3339();
    let mut fresh = Vec::new();
    for path in files {
        let len = fs::metadata(&path).map(|meta| meta.len()).unwrap_or(0);
        if len < 32 || len > 80 * 1024 * 1024 {
            skipped += 1;
            continue;
        }
        if data.history.iter().any(|item| same_history_path(&item.path, &path))
            || fresh.iter().any(|item: &HistoryItem| same_history_path(&item.path, &path))
        {
            already += 1;
            continue;
        }
        let bytes = match fs::read(&path) {
            Ok(bytes) => bytes,
            Err(_) => {
                skipped += 1;
                continue;
            }
        };
        let report = match crate::png_meta::inspect_bytes(&bytes) {
            Ok(report) if report.has_metadata => report,
            _ => {
                skipped += 1;
                continue;
            }
        };
        let (width, height) = match (report.width, report.height) {
            (Some(w), Some(h)) if w > 0 && h > 0 => (w, h),
            _ => png_pixel_size(&bytes).unwrap_or((0, 0)),
        };
        fresh.push(HistoryItem {
            id: Uuid::new_v4().to_string(),
            path: path.to_string_lossy().into_owned(),
            created_at: now.clone(),
            model: report.model,
            prompt: report.prompt,
            negative_prompt: report.negative,
            seed: report.seed.unwrap_or(0),
            width,
            height,
            steps: report.steps.unwrap_or(0),
            sampler: report.sampler,
            kind: if report.kind.is_empty() { "import".into() } else { report.kind },
            session_id: String::new(),
            group_id: group_id.clone(),
        });
        imported += 1;
    }
    if !fresh.is_empty() {
        fresh.append(&mut data.history);
        fresh.truncate(500);
        data.history = fresh;
        save_file(&data)?;
    }
    Ok(HistoryFolderImport {
        imported,
        skipped,
        already,
        scanned,
        cancelled: false,
    })
}

fn unique_path(dir: &Path, name: &str, ext: &str) -> PathBuf {
    let mut dest = dir.join(format!("{name}.{ext}"));
    let mut n = 2;
    while dest.exists() {
        dest = dir.join(format!("{name}_{n}.{ext}"));
        n += 1;
    }
    dest
}

pub fn save_image_bytes(
    bytes: &[u8],
    prefix: &str,
    seed: u32,
    ext: &str,
) -> Result<PathBuf, String> {
    let dir = default_output_dir();
    fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let stamp = chrono::Local::now().format("%Y%m%d-%H%M%S");
    let stem = if prefix.trim().is_empty() {
        format!("{stamp}_seed{seed}")
    } else {
        format!("{}_{stamp}_seed{seed}", sanitize(prefix))
    };
    let dest = unique_path(&dir, &stem, ext);
    fs::write(&dest, bytes).map_err(|e| e.to_string())?;
    Ok(dest)
}

fn sanitize(name: &str) -> String {
    name.chars()
        .map(|c| if r#"<>:"/\|?*"#.contains(c) { '_' } else { c })
        .collect::<String>()
        .trim()
        .chars()
        .take(40)
        .collect()
}

fn folder_name(name: &str) -> String {
    let cleaned: String = name
        .chars()
        .map(|c| {
            if c.is_control() || r#"<>:"/\|?*"#.contains(c) {
                '_'
            } else {
                c
            }
        })
        .collect();
    let cleaned = cleaned.trim().trim_matches(|c: char| c == '.' || c == ' ');
    if cleaned.is_empty() {
        "分组".into()
    } else {
        cleaned.chars().take(80).collect()
    }
}

fn group_folder(name: &str) -> PathBuf {
    default_output_dir().join(folder_name(name))
}

fn paths_eq(a: &str, b: &str) -> bool {
    let left = PathBuf::from(a);
    let right = PathBuf::from(b);
    if left == right {
        return true;
    }
    match (left.canonicalize(), right.canonicalize()) {
        (Ok(x), Ok(y)) => x == y,
        _ => false,
    }
}

fn replace_stored_path(data: &mut PersistFile, from: &str, to: &str) {
    if from == to {
        return;
    }
    for item in &mut data.history {
        if paths_eq(&item.path, from) {
            item.path = to.to_string();
        }
    }
    for session in &mut data.sessions {
        if paths_eq(&session.thumbnail_path, from) {
            session.thumbnail_path = to.to_string();
        }
        for path in &mut session.image_paths {
            if paths_eq(path, from) {
                *path = to.to_string();
            }
        }
    }
}

fn place_file(src: &Path, dest_dir: &Path) -> Result<PathBuf, String> {
    if !src.is_file() {
        return Err(format!("找不到文件 {}", src.display()));
    }
    fs::create_dir_all(dest_dir).map_err(|e| format!("无法创建文件夹 {}：{e}", dest_dir.display()))?;
    let file_name = src
        .file_name()
        .ok_or_else(|| "无效文件名".to_string())?;
    if let (Ok(current), Ok(dir)) = (src.canonicalize(), dest_dir.canonicalize()) {
        if current.parent() == Some(dir.as_path()) {
            return Ok(src.to_path_buf());
        }
    }
    let mut dest = dest_dir.join(file_name);
    if dest.exists() && !paths_eq(&src.to_string_lossy(), &dest.to_string_lossy()) {
        let stem = Path::new(file_name)
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or("image");
        let ext = Path::new(file_name)
            .extension()
            .and_then(|s| s.to_str())
            .unwrap_or("png");
        dest = unique_path(dest_dir, stem, ext);
    }
    if paths_eq(&src.to_string_lossy(), &dest.to_string_lossy()) {
        return Ok(dest);
    }
    if fs::rename(src, &dest).is_err() {
        fs::copy(src, &dest).map_err(|e| format!("移动失败：{e}"))?;
        fs::remove_file(src).map_err(|e| format!("移动后无法删除原文件：{e}"))?;
    }
    Ok(dest)
}

fn move_history_path(data: &mut PersistFile, path: &str, dest_dir: &Path) -> Result<bool, String> {
    let src = PathBuf::from(path);
    if !src.is_file() {
        return Ok(false);
    }
    let dest = place_file(&src, dest_dir)?;
    let next = dest.to_string_lossy().into_owned();
    let changed = !paths_eq(path, &next);
    replace_stored_path(data, path, &next);
    Ok(changed)
}

fn locate_image_file(stored: &str, output_dir: &Path, group_folders: &[PathBuf]) -> Option<PathBuf> {
    let direct = PathBuf::from(stored);
    if direct.is_file() {
        return Some(direct);
    }
    let name = direct.file_name()?;
    let root = output_dir.join(name);
    if root.is_file() {
        return Some(root);
    }
    for folder in group_folders {
        let candidate = folder.join(name);
        if candidate.is_file() {
            return Some(candidate);
        }
    }
    None
}

fn group_id_for_file(data: &PersistFile, path: &Path) -> String {
    let Some(parent) = path.parent() else {
        return String::new();
    };
    let Ok(parent) = parent.canonicalize() else {
        return String::new();
    };
    for group in &data.history_groups {
        if group_folder(&group.name)
            .canonicalize()
            .ok()
            .is_some_and(|folder| folder == parent)
        {
            return group.id.clone();
        }
    }
    String::new()
}

fn history_kind_from_report(report: &crate::png_meta::MetadataReport) -> String {
    let img2img = report.entries.iter().any(|(key, value)| {
        key.eq_ignore_ascii_case("Comment")
            && (value.contains("Img2ImgRequest") || value.contains("InfillingRequest"))
    });
    if img2img {
        "i2i".into()
    } else if report.kind.is_empty() {
        "import".into()
    } else {
        report.kind.clone()
    }
}

fn history_tracks_file(data: &PersistFile, id: &str, file: &Path) -> bool {
    data.history.iter().any(|item| {
        item.id == id
            || same_history_path(&item.path, file)
            || (Path::new(&item.path).file_name() == file.file_name()
                && Path::new(&item.path).is_file())
    })
}

fn restored_history_item(id: &str, path: &Path, session_id: &str, group_id: String) -> HistoryItem {
    let bytes = fs::read(path).unwrap_or_default();
    let report = crate::png_meta::inspect_bytes(&bytes).ok();
    let (width, height) = report
        .as_ref()
        .and_then(|report| match (report.width, report.height) {
            (Some(w), Some(h)) if w > 0 && h > 0 => Some((w, h)),
            _ => None,
        })
        .or_else(|| png_pixel_size(&bytes))
        .unwrap_or((0, 0));
    let created_at = fs::metadata(path)
        .and_then(|meta| meta.modified())
        .ok()
        .map(|time| chrono::DateTime::<chrono::Local>::from(time).to_rfc3339())
        .unwrap_or_else(|| chrono::Local::now().to_rfc3339());
    HistoryItem {
        id: id.to_string(),
        path: path.to_string_lossy().into_owned(),
        created_at,
        model: report
            .as_ref()
            .map(|report| report.model.clone())
            .unwrap_or_default(),
        prompt: report
            .as_ref()
            .map(|report| report.prompt.clone())
            .unwrap_or_default(),
        negative_prompt: report
            .as_ref()
            .map(|report| report.negative.clone())
            .unwrap_or_default(),
        seed: report.as_ref().and_then(|report| report.seed).unwrap_or(0),
        width,
        height,
        steps: report.as_ref().and_then(|report| report.steps).unwrap_or(0),
        sampler: report
            .as_ref()
            .map(|report| report.sampler.clone())
            .unwrap_or_default(),
        kind: report
            .as_ref()
            .map(history_kind_from_report)
            .unwrap_or_else(|| "import".into()),
        session_id: session_id.to_string(),
        group_id,
    }
}

fn repair_history_files(data: &mut PersistFile) -> bool {
    let mut changed = false;
    let output_dir = output_dir_from(&data.settings);
    let group_folders: Vec<PathBuf> = data
        .history_groups
        .iter()
        .map(|group| output_dir.join(folder_name(&group.name)))
        .collect();
    let snapshot: Vec<(usize, String)> = data
        .history
        .iter()
        .enumerate()
        .map(|(index, item)| (index, item.path.clone()))
        .collect();
    for (index, path) in snapshot {
        if Path::new(&path).is_file() {
            continue;
        }
        let Some(found) = locate_image_file(&path, &output_dir, &group_folders) else {
            continue;
        };
        let next = found.to_string_lossy().into_owned();
        let group_id = group_id_for_file(data, &found);
        if let Some(item) = data.history.get_mut(index) {
            item.path = next;
            if !group_id.is_empty() {
                item.group_id = group_id;
            }
            changed = true;
        }
    }

    // History only keeps the newest 500 images. Session records still list every
    // image ever saved, so restoring those missing ids would re-read thousands of
    // files on every launch and then throw them away again.
    if data.history.len() >= 500 {
        return changed;
    }

    let mut known_ids: HashSet<String> = data.history.iter().map(|item| item.id.clone()).collect();
    let mut restored = Vec::new();
    let sessions = data.sessions.clone();
    for session in sessions {
        if data.history.len() + restored.len() >= 500 {
            break;
        }
        for (index, id) in session.image_ids.iter().enumerate() {
            if data.history.len() + restored.len() >= 500 {
                break;
            }
            if id.trim().is_empty() || !known_ids.insert(id.clone()) {
                continue;
            }
            let stored = session
                .image_paths
                .get(index)
                .cloned()
                .unwrap_or_default();
            if stored.is_empty() {
                continue;
            }
            let Some(found) = locate_image_file(&stored, &output_dir, &group_folders) else {
                continue;
            };
            if history_tracks_file(data, id, &found)
                || restored.iter().any(|item: &HistoryItem| same_history_path(&item.path, &found))
            {
                continue;
            }
            let group_id = group_id_for_file(data, &found);
            restored.push(restored_history_item(id, &found, &session.id, group_id));
        }
    }
    if !restored.is_empty() {
        for item in restored {
            let pos = data
                .history
                .iter()
                .position(|existing| existing.created_at < item.created_at)
                .unwrap_or(data.history.len());
            data.history.insert(pos, item);
        }
        data.history.truncate(500);
        changed = true;
    }
    changed
}

#[tauri::command]
pub fn settings_get() -> AppSettings {
    public_settings(load_settings())
}

#[tauri::command]
pub fn settings_save(settings: AppSettings) -> Result<AppSettings, String> {
    save_settings(settings)
}

#[tauri::command]
pub async fn history_list() -> Vec<HistoryItem> {
    tauri::async_runtime::spawn_blocking(list_history)
        .await
        .unwrap_or_default()
}

/// 按传入的 id 顺序重排这些条目，其它条目留在原来的位置。
#[tauri::command]
pub fn history_reorder(ids: Vec<String>) -> Result<(), String> {
    let _persist = lock_persist();
    let mut data = load_file();
    let mut queued = Vec::new();
    for id in &ids {
        if queued.iter().any(|item: &HistoryItem| &item.id == id) {
            continue;
        }
        if let Some(item) = data.history.iter().find(|item| &item.id == id) {
            queued.push(item.clone());
        }
    }
    if queued.is_empty() {
        return Ok(());
    }
    let mut cursor = 0usize;
    for item in data.history.iter_mut() {
        if ids.iter().any(|id| id == &item.id) && cursor < queued.len() {
            *item = queued[cursor].clone();
            cursor += 1;
        }
    }
    save_file(&data)
}

#[tauri::command]
pub async fn history_import_folder(app: AppHandle, group_id: Option<String>) -> Result<HistoryFolderImport, String> {
    let folder = app
        .dialog()
        .file()
        .set_title("选择含有元数据图片的文件夹")
        .blocking_pick_folder();
    let Some(folder) = folder.and_then(|picked| picked.into_path().ok()) else {
        return Ok(HistoryFolderImport {
            imported: 0,
            skipped: 0,
            already: 0,
            scanned: 0,
            cancelled: true,
        });
    };
    let group_id = group_id.unwrap_or_default();
    tauri::async_runtime::spawn_blocking(move || import_folder_metadata(&folder, &group_id))
        .await
        .map_err(|e| e.to_string())?
}

#[tauri::command]
pub fn history_delete(id: String) -> Result<(), String> {
    delete_history(&id)
}

#[tauri::command]
pub fn history_groups_list() -> Vec<HistoryGroup> {
    load_file().history_groups
}

#[tauri::command]
pub fn history_group_create(name: String) -> Result<HistoryGroup, String> {
    let _persist = lock_persist();
    let name = name.trim().to_string();
    if name.is_empty() {
        return Err("分组名不能为空".into());
    }
    let mut data = load_file();
    if data
        .history_groups
        .iter()
        .any(|g| g.name.eq_ignore_ascii_case(&name))
    {
        return Err("已有同名分组".into());
    }
    let group = HistoryGroup {
        id: Uuid::new_v4().to_string(),
        name,
        created_at: chrono::Local::now().to_rfc3339(),
    };
    data.history_groups.push(group.clone());
    save_file(&data)?;
    Ok(group)
}

#[tauri::command]
pub fn history_group_rename(id: String, name: String) -> Result<HistoryGroup, String> {
    let _persist = lock_persist();
    let name = name.trim().to_string();
    if name.is_empty() {
        return Err("分组名不能为空".into());
    }
    let mut data = load_file();
    if data
        .history_groups
        .iter()
        .any(|g| g.id != id && g.name.eq_ignore_ascii_case(&name))
    {
        return Err("已有同名分组".into());
    }
    let group = data
        .history_groups
        .iter_mut()
        .find(|g| g.id == id)
        .ok_or_else(|| "找不到该分组".to_string())?;
    let old_name = group.name.clone();
    group.name = name.clone();
    let cloned = group.clone();
    let old_dir = group_folder(&old_name);
    let new_dir = group_folder(&name);
    if old_dir != new_dir && old_dir.is_dir() {
        if new_dir.exists() {
            let entries = fs::read_dir(&old_dir).map_err(|e| e.to_string())?;
            for entry in entries.flatten() {
                let path = entry.path();
                if path.is_file() {
                    let old = path.to_string_lossy().into_owned();
                    let _ = move_history_path(&mut data, &old, &new_dir);
                }
            }
        } else if let Some(parent) = new_dir.parent() {
            fs::create_dir_all(parent).map_err(|e| e.to_string())?;
            fs::rename(&old_dir, &new_dir).map_err(|e| format!("重命名分组文件夹失败：{e}"))?;
            rewrite_dir_prefix(&mut data, &old_dir, &new_dir);
        }
    }
    save_file(&data)?;
    Ok(cloned)
}

fn rewrite_dir_prefix(data: &mut PersistFile, old_dir: &Path, new_dir: &Path) {
    let rewrite = |path: &str| -> String {
        let buf = PathBuf::from(path);
        let old_parts: Vec<_> = old_dir.components().collect();
        let parts: Vec<_> = buf.components().collect();
        if parts.len() >= old_parts.len() && parts[..old_parts.len()] == old_parts[..] {
            let rest: PathBuf = parts[old_parts.len()..].iter().collect();
            return new_dir.join(rest).to_string_lossy().into_owned();
        }
        path.to_string()
    };
    for item in &mut data.history {
        item.path = rewrite(&item.path);
    }
    for session in &mut data.sessions {
        session.thumbnail_path = rewrite(&session.thumbnail_path);
        for path in &mut session.image_paths {
            *path = rewrite(path);
        }
    }
}

#[tauri::command]
pub fn history_group_delete(id: String) -> Result<(), String> {
    let _persist = lock_persist();
    let mut data = load_file();
    let root = default_output_dir();
    let paths: Vec<String> = data
        .history
        .iter()
        .filter(|item| item.group_id == id)
        .map(|item| item.path.clone())
        .collect();
    for path in paths {
        if Path::new(&path).is_file() {
            let _ = move_history_path(&mut data, &path, &root);
        }
    }
    data.history_groups.retain(|g| g.id != id);
    for item in &mut data.history {
        if item.group_id == id {
            item.group_id.clear();
        }
    }
    save_file(&data)
}

#[tauri::command]
pub fn history_set_group(id: String, group_id: String) -> Result<HistoryItem, String> {
    let _persist = lock_persist();
    let mut data = load_file();
    let repaired = repair_history_files(&mut data);
    if !group_id.is_empty() && !data.history_groups.iter().any(|g| g.id == group_id) {
        return Err("找不到该分组".into());
    }
    let path = data
        .history
        .iter()
        .find(|h| h.id == id)
        .map(|h| h.path.clone())
        .ok_or_else(|| "找不到该历史记录".to_string())?;
    if !Path::new(&path).is_file() {
        if repaired {
            let _ = save_file(&data);
        }
        return Err("找不到图片文件，无法放进分组文件夹".into());
    }
    let dest = if group_id.is_empty() {
        default_output_dir()
    } else {
        let name = data
            .history_groups
            .iter()
            .find(|g| g.id == group_id)
            .map(|g| g.name.clone())
            .ok_or_else(|| "找不到该分组".to_string())?;
        group_folder(&name)
    };
    move_history_path(&mut data, &path, &dest)?;
    let item = data
        .history
        .iter_mut()
        .find(|h| h.id == id)
        .ok_or_else(|| "找不到该历史记录".to_string())?;
    item.group_id = group_id;
    let cloned = item.clone();
    save_file(&data)?;
    Ok(cloned)
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ArrangeGroupsResult {
    pub moved: u32,
    pub missing: u32,
    pub failed: u32,
}

#[tauri::command]
pub fn history_arrange_groups() -> Result<ArrangeGroupsResult, String> {
    let _persist = lock_persist();
    let mut data = load_file();
    let _ = repair_history_files(&mut data);
    let groups: Vec<(String, String)> = data
        .history_groups
        .iter()
        .map(|g| (g.id.clone(), g.name.clone()))
        .collect();
    let plan: Vec<(String, PathBuf)> = data
        .history
        .iter()
        .filter(|item| !item.group_id.is_empty())
        .filter_map(|item| {
            let name = groups
                .iter()
                .find(|(id, _)| id == &item.group_id)?
                .1
                .clone();
            Some((item.path.clone(), group_folder(&name)))
        })
        .collect();
    let mut moved = 0u32;
    let mut missing = 0u32;
    let mut failed = 0u32;
    for (path, dir) in plan {
        if !Path::new(&path).is_file() {
            missing += 1;
            continue;
        }
        match move_history_path(&mut data, &path, &dir) {
            Ok(true) => moved += 1,
            Ok(false) => {}
            Err(_) => failed += 1,
        }
    }
    save_file(&data)?;
    Ok(ArrangeGroupsResult {
        moved,
        missing,
        failed,
    })
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FiledImage {
    pub path: String,
    pub source_path: String,
    #[serde(default)]
    pub name: String,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FiledImagesResult {
    pub moved: u32,
    pub skipped: u32,
    pub paths: Vec<String>,
}

fn folder_for_source(data: &PersistFile, source_path: &str) -> PathBuf {
    if let Some(item) = data
        .history
        .iter()
        .find(|item| item.path == source_path || paths_eq(&item.path, source_path))
    {
        if !item.group_id.is_empty() {
            if let Some(group) = data.history_groups.iter().find(|g| g.id == item.group_id) {
                return group_folder(&group.name);
            }
        }
    }
    let source = PathBuf::from(source_path);
    if let Some(parent) = source.parent() {
        if parent.as_os_str().len() > 0 && parent.is_dir() {
            return parent.to_path_buf();
        }
    }
    default_output_dir()
}

fn ordered_stem(name: &str) -> String {
    let cleaned: String = name
        .chars()
        .map(|c| {
            if c.is_control() || r#"<>:"/\|?*"#.contains(c) {
                '_'
            } else {
                c
            }
        })
        .collect();
    cleaned.trim().trim_matches('.').trim().to_string()
}

fn cleaned_stem(source_path: &str) -> String {
    let raw = Path::new(source_path)
        .file_stem()
        .and_then(|name| name.to_str())
        .unwrap_or("cleaned");
    let cleaned: String = raw
        .chars()
        .map(|c| {
            if c.is_control() || r#"<>:"/\|?*"#.contains(c) {
                '_'
            } else {
                c
            }
        })
        .collect();
    let cleaned = cleaned.trim().trim_matches('.').trim();
    if cleaned.is_empty() {
        "cleaned".into()
    } else {
        format!("{cleaned}_cleaned")
    }
}

#[tauri::command]
pub fn file_cleaned_images(items: Vec<FiledImage>, dest_dir: Option<String>) -> Result<FiledImagesResult, String> {
    let chosen = dest_dir.as_deref().map(str::trim).filter(|dir| !dir.is_empty()).map(PathBuf::from);
    let data = if chosen.is_some() { None } else { Some(load_file()) };
    let mut moved = 0u32;
    let mut skipped = 0u32;
    let mut paths = Vec::with_capacity(items.len());
    for item in items {
        let src = PathBuf::from(&item.path);
        if !src.is_file() {
            skipped += 1;
            paths.push(item.path);
            continue;
        }
        let dest_dir = if let Some(dir) = &chosen {
            dir.clone()
        } else {
            folder_for_source(data.as_ref().expect("history"), &item.source_path)
        };
        fs::create_dir_all(&dest_dir)
            .map_err(|e| format!("无法创建文件夹 {}：{e}", dest_dir.display()))?;
        let stem = ordered_stem(&item.name);
        let stem = if stem.is_empty() {
            cleaned_stem(&item.source_path)
        } else {
            stem
        };
        let dest = unique_path(&dest_dir, &stem, "png");
        if paths_eq(&item.path, &dest.to_string_lossy()) {
            paths.push(dest.to_string_lossy().into_owned());
            continue;
        }
        if fs::rename(&src, &dest).is_err() {
            fs::copy(&src, &dest).map_err(|e| format!("保存失败：{e}"))?;
            let _ = fs::remove_file(&src);
        }
        moved += 1;
        paths.push(dest.to_string_lossy().into_owned());
    }
    Ok(FiledImagesResult {
        moved,
        skipped,
        paths,
    })
}

#[tauri::command]
pub fn copy_numbered_images(items: Vec<FiledImage>, dest_dir: String) -> Result<FiledImagesResult, String> {
    let dest_dir = PathBuf::from(dest_dir.trim());
    if dest_dir.as_os_str().is_empty() {
        return Err("先选择目录".into());
    }
    fs::create_dir_all(&dest_dir).map_err(|e| format!("无法创建文件夹 {}：{e}", dest_dir.display()))?;
    let mut moved = 0u32;
    let mut skipped = 0u32;
    let mut paths = Vec::with_capacity(items.len());
    for item in items {
        let src = PathBuf::from(&item.path);
        if !src.is_file() {
            skipped += 1;
            paths.push(String::new());
            continue;
        }
        let stem = ordered_stem(&item.name);
        let stem = if stem.is_empty() { "mosaic".to_string() } else { stem };
        let dest = unique_path(&dest_dir, &stem, "png");
        let bytes = crate::apng::clean_png_bytes(&src)?;
        fs::write(&dest, bytes).map_err(|e| format!("保存到 {} 失败：{e}", dest.display()))?;
        moved += 1;
        paths.push(dest.to_string_lossy().into_owned());
    }
    Ok(FiledImagesResult { moved, skipped, paths })
}

fn windows_select_arg(path: &str) -> String {
    format!("/select,\"{}\"", path.replace('/', "\\"))
}

#[tauri::command]
pub fn reveal_in_folder(path: String) -> Result<(), String> {
    let file = PathBuf::from(&path);
    if !file.exists() {
        return Err("文件不存在，可能已被移动或删除。".into());
    }
    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        std::process::Command::new("explorer")
            .raw_arg(windows_select_arg(&file.to_string_lossy()))
            .spawn()
            .map_err(|e| e.to_string())?;
    }
    #[cfg(target_os = "macos")]
    {
        std::process::Command::new("open")
            .args(["-R", &path])
            .spawn()
            .map_err(|e| e.to_string())?;
    }
    #[cfg(all(not(target_os = "windows"), not(target_os = "macos")))]
    {
        let dir = file.parent().unwrap_or(file.as_path());
        std::process::Command::new("xdg-open")
            .arg(dir)
            .spawn()
            .map_err(|e| e.to_string())?;
    }
    Ok(())
}

#[tauri::command]
pub fn account_get() -> AccountSummary {
    get_account()
}

#[tauri::command]
pub async fn pick_output_dir(app: AppHandle) -> Result<Option<String>, String> {
    let folder = app.dialog().file().blocking_pick_folder();
    Ok(folder.map(|p| p.into_path().ok().map(|x| x.to_string_lossy().into_owned()).unwrap_or_default()).filter(|s| !s.is_empty()))
}

#[tauri::command]
pub fn open_output_dir() -> Result<(), String> {
    let dir = default_output_dir();
    fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    #[cfg(target_os = "windows")]
    {
        std::process::Command::new("explorer")
            .arg(dir)
            .spawn()
            .map_err(|e| e.to_string())?;
    }
    #[cfg(not(target_os = "windows"))]
    {
        let _ = std::process::Command::new("xdg-open").arg(dir).spawn();
    }
    Ok(())
}

fn encode_image_data_url(bytes: &[u8]) -> String {
    let mime = if bytes.starts_with(&[0x89, 0x50, 0x4e, 0x47]) {
        "image/png"
    } else if bytes.starts_with(&[0xff, 0xd8, 0xff]) {
        "image/jpeg"
    } else if bytes.starts_with(&[0x52, 0x49, 0x46, 0x46]) {
        "image/webp"
    } else if bytes.starts_with(&[0x47, 0x49, 0x46]) {
        "image/gif"
    } else {
        "application/octet-stream"
    };
    format!(
        "data:{mime};base64,{}",
        base64::Engine::encode(&base64::engine::general_purpose::STANDARD, bytes)
    )
}

fn looks_like_image(bytes: &[u8]) -> bool {
    bytes.starts_with(&[0x89, 0x50, 0x4e, 0x47])
        || bytes.starts_with(&[0xff, 0xd8, 0xff])
        || bytes.starts_with(&[0x52, 0x49, 0x46, 0x46])
        || bytes.starts_with(&[0x47, 0x49, 0x46])
        || bytes.starts_with(&[0x42, 0x4d])
}

fn read_image_bytes_retry(path: &str) -> Result<Vec<u8>, String> {
    let mut last = "文件为空".to_string();
    for attempt in 0..5 {
        if let Ok(meta) = fs::metadata(path) {
            if meta.len() > 40 * 1024 * 1024 {
                return Err("图片超过 40MB，无法直接导入。".into());
            }
        }
        match fs::read(path) {
            Ok(bytes) if !bytes.is_empty() => return Ok(bytes),
            Ok(_) => last = "QQ 缓存还在写入，请再试一次。".into(),
            Err(e) => last = e.to_string(),
        }
        std::thread::sleep(std::time::Duration::from_millis(70 * (attempt + 1)));
    }
    Err(last)
}

fn library_dir() -> Result<PathBuf, String> {
    let dir = data_dir()?.join("library");
    fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    Ok(dir)
}

fn decode_library_data_url(value: &str) -> Result<(&'static str, Vec<u8>), String> {
    let rest = value.strip_prefix("data:").ok_or("不是图片数据")?;
    let (meta, data) = rest.split_once(',').ok_or("图片数据不完整")?;
    let ext = if meta.contains("jpeg") || meta.contains("jpg") {
        "jpg"
    } else if meta.contains("webp") {
        "webp"
    } else if meta.contains("gif") {
        "gif"
    } else if meta.contains("bmp") {
        "bmp"
    } else {
        "png"
    };
    if !meta.contains(";base64") {
        return Err("图片编码无法识别".into());
    }
    let bytes = base64::engine::general_purpose::STANDARD
        .decode(data.trim())
        .map_err(|e| e.to_string())?;
    if bytes.len() > 40 * 1024 * 1024 {
        return Err("图片超过 40MB，无法存入库。".into());
    }
    if bytes.is_empty() {
        return Err("图片是空的".into());
    }
    Ok((ext, bytes))
}

#[tauri::command]
pub fn library_save_image(id: String, data_url: String) -> Result<String, String> {
    let id: String = id
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || *c == '-')
        .collect();
    if id.is_empty() {
        return Err("无效的图片编号".into());
    }
    let (ext, bytes) = decode_library_data_url(&data_url)?;
    let path = library_dir()?.join(format!("{id}.{ext}"));
    fs::write(&path, bytes).map_err(|e| e.to_string())?;
    Ok(path.to_string_lossy().to_string())
}

#[tauri::command]
pub fn library_delete_image(path: String) -> Result<(), String> {
    let dir = library_dir()?;
    let path = PathBuf::from(&path);
    if path.starts_with(&dir) {
        let _ = fs::remove_file(path);
    }
    Ok(())
}

#[tauri::command]
pub async fn read_image_data_url(path: String) -> Result<String, String> {
    if path.starts_with("http://") || path.starts_with("https://") {
        return Err("远程图片请走 fetch_remote_image。".into());
    }
    tauri::async_runtime::spawn_blocking(move || {
        let bytes = read_image_bytes_retry(&path)?;
        if !looks_like_image(&bytes) {
            return Err("拖入的不是图片文件。".into());
        }
        Ok(encode_image_data_url(&bytes))
    })
    .await
    .map_err(|e| e.to_string())?
}

fn sort_sessions(sessions: &mut [SessionRecord]) {
    sessions.sort_by(|a, b| b.saved_at.cmp(&a.saved_at));
}

#[tauri::command]
pub fn sessions_list() -> Vec<SessionRecord> {
    let mut data = load_file();
    sort_sessions(&mut data.sessions);
    data.sessions
}

#[tauri::command]
pub fn session_upsert(payload: SessionUpsert) -> Result<SessionRecord, String> {
    let _persist = lock_persist();
    let mut data = load_file();
    let now = chrono::Local::now().to_rfc3339();
    let incoming_id = payload
        .id
        .as_ref()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty());

    if let Some(id) = incoming_id {
        if let Some(existing) = data.sessions.iter_mut().find(|s| s.id == id) {
            existing.saved_at = now;
            existing.params = payload.params;
            existing.characters = payload.characters;
            existing.i2i_strength = payload.i2i_strength;
            existing.batch_count = payload.batch_count.max(1);
            for (idx, image_id) in payload.image_ids.iter().enumerate() {
                if !existing.image_ids.contains(image_id) {
                    existing.image_ids.insert(0, image_id.clone());
                    if let Some(path) = payload.image_paths.get(idx) {
                        existing.image_paths.insert(0, path.clone());
                    }
                }
            }
            existing.image_count = existing.image_ids.len() as u32;
            if existing.thumbnail_path.is_empty() {
                if let Some(path) = payload.thumbnail_path.filter(|s| !s.is_empty()) {
                    existing.thumbnail_path = path;
                } else if let Some(path) = existing.image_paths.first() {
                    existing.thumbnail_path = path.clone();
                }
            }
            data.current_session_id = Some(id);
            let cloned = existing.clone();
            save_file(&data)?;
            return Ok(cloned);
        }
    }

    let id = Uuid::new_v4().to_string();
    let thumbnail = payload
        .thumbnail_path
        .filter(|s| !s.is_empty())
        .or_else(|| payload.image_paths.first().cloned())
        .unwrap_or_default();
    let rec = SessionRecord {
        id: id.clone(),
        saved_at: now,
        image_count: payload.image_ids.len() as u32,
        thumbnail_path: thumbnail,
        params: payload.params,
        characters: payload.characters,
        i2i_strength: payload.i2i_strength,
        batch_count: payload.batch_count.max(1),
        image_ids: payload.image_ids,
        image_paths: payload.image_paths,
    };
    data.sessions.insert(0, rec.clone());
    data.current_session_id = Some(id);
    save_file(&data)?;
    Ok(rec)
}

#[tauri::command]
pub fn session_load(id: String) -> Result<SessionRecord, String> {
    let _persist = lock_persist();
    let mut data = load_file();
    let rec = data
        .sessions
        .iter()
        .find(|s| s.id == id)
        .cloned()
        .ok_or_else(|| "找不到该会话".to_string())?;
    data.current_session_id = Some(id);
    save_file(&data)?;
    Ok(rec)
}

#[tauri::command]
pub fn session_delete(id: String) -> Result<(), String> {
    let _persist = lock_persist();
    let mut data = load_file();
    data.sessions.retain(|s| s.id != id);
    if data.current_session_id.as_deref() == Some(id.as_str()) {
        data.current_session_id = None;
    }
    save_file(&data)
}

#[tauri::command]
pub fn session_new() -> Result<String, String> {
    let _persist = lock_persist();
    let mut data = load_file();
    data.current_session_id = None;
    save_file(&data)?;
    Ok(String::new())
}

#[cfg(test)]
mod tests {
    use super::{folder_name, windows_select_arg, would_wipe_library, PersistFile};

    #[test]
    fn save_refuses_to_replace_a_library_with_an_empty_one() {
        let disk = PersistFile {
            history: vec![super::HistoryItem {
                id: "1".into(),
                path: "a.png".into(),
                created_at: String::new(),
                model: String::new(),
                prompt: String::new(),
                negative_prompt: String::new(),
                seed: 0,
                width: 1,
                height: 1,
                steps: 1,
                sampler: String::new(),
                kind: String::new(),
                session_id: String::new(),
                group_id: String::new(),
            }; 10],
            ..PersistFile::default()
        };
        assert!(would_wipe_library(&disk, &PersistFile::default()));
        let mut kept = disk.clone();
        kept.history.pop();
        assert!(!would_wipe_library(&disk, &kept));
    }

    #[test]
    fn folder_name_keeps_group_title() {
        assert_eq!(folder_name("卡提"), "卡提");
    }

    #[test]
    fn folder_name_strips_windows_reserved_chars() {
        assert_eq!(folder_name(r#"a/b:c*?"#), "a_b_c__");
        assert_eq!(folder_name("  ...  "), "分组");
    }

    #[test]
    fn select_arg_keeps_spaces_inside_quotes() {
        assert_eq!(
            windows_select_arg(r"D:\图\Langbai NovelAI Studio\a.png"),
            r#"/select,"D:\图\Langbai NovelAI Studio\a.png""#
        );
    }
}
