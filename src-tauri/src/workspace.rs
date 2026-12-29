use crate::store::data_dir;
use base64::Engine;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

static WORKSPACE_LOCK: Mutex<()> = Mutex::new(());

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
struct WorkspaceFile {
    #[serde(default)]
    params: Value,
    #[serde(default)]
    characters: Value,
    #[serde(default)]
    current_session_id: String,
    #[serde(default)]
    i2i_strength: f64,
    #[serde(default)]
    i2i_noise: f64,
    #[serde(default = "default_batch")]
    batch_count: u32,
    #[serde(default = "default_true")]
    normalize_vibe: bool,
    #[serde(default)]
    position_custom: bool,
    #[serde(default)]
    i2i_file: String,
    #[serde(default)]
    precise_references: Vec<PreciseFile>,
    #[serde(default)]
    vibe_images: Vec<VibeFile>,
}

fn default_batch() -> u32 {
    1
}

fn default_true() -> bool {
    true
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
struct PreciseFile {
    #[serde(default)]
    id: String,
    #[serde(default)]
    file: String,
    #[serde(default, rename = "type")]
    kind: String,
    #[serde(default)]
    strength: f64,
    #[serde(default)]
    fidelity: f64,
    #[serde(default = "default_true")]
    enabled: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
struct VibeFile {
    #[serde(default)]
    id: String,
    #[serde(default)]
    file: String,
    #[serde(default)]
    info_extracted: f64,
    #[serde(default)]
    strength: f64,
    #[serde(default = "default_true")]
    enabled: bool,
    #[serde(default)]
    name: String,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WorkspaceSave {
    #[serde(default)]
    pub params: Value,
    #[serde(default)]
    pub characters: Value,
    #[serde(default)]
    pub current_session_id: String,
    #[serde(default)]
    pub i2i_strength: f64,
    #[serde(default)]
    pub i2i_noise: f64,
    #[serde(default = "default_batch")]
    pub batch_count: u32,
    #[serde(default = "default_true")]
    pub normalize_vibe: bool,
    #[serde(default)]
    pub position_custom: bool,
    #[serde(default)]
    pub i2i_image: String,
    #[serde(default)]
    pub i2i_unchanged: bool,
    #[serde(default)]
    pub precise_references: Vec<PreciseSave>,
    #[serde(default)]
    pub vibe_images: Vec<VibeSave>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PreciseSave {
    #[serde(default)]
    pub id: String,
    #[serde(default)]
    pub preview_url: String,
    #[serde(default, rename = "type")]
    pub kind: String,
    #[serde(default)]
    pub strength: f64,
    #[serde(default)]
    pub fidelity: f64,
    #[serde(default = "default_true")]
    pub enabled: bool,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct VibeSave {
    #[serde(default)]
    pub id: String,
    #[serde(default)]
    pub preview_url: String,
    #[serde(default)]
    pub info_extracted: f64,
    #[serde(default)]
    pub strength: f64,
    #[serde(default = "default_true")]
    pub enabled: bool,
    #[serde(default)]
    pub name: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PreciseLoad {
    pub id: String,
    pub preview_url: String,
    #[serde(rename = "type")]
    pub kind: String,
    pub strength: f64,
    pub fidelity: f64,
    pub enabled: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct VibeLoad {
    pub id: String,
    pub preview_url: String,
    pub info_extracted: f64,
    pub strength: f64,
    pub enabled: bool,
    pub name: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WorkspaceLoad {
    pub params: Value,
    pub characters: Value,
    pub current_session_id: String,
    pub i2i_strength: f64,
    pub i2i_noise: f64,
    pub batch_count: u32,
    pub normalize_vibe: bool,
    pub position_custom: bool,
    pub i2i_image: String,
    pub precise_references: Vec<PreciseLoad>,
    pub vibe_images: Vec<VibeLoad>,
}

fn workspace_dir_in(root: &Path) -> Result<PathBuf, String> {
    let dir = root.join("workspace");
    fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    Ok(dir)
}

fn workspace_path_in(root: &Path) -> PathBuf {
    root.join("workspace.json")
}

fn decode_image(value: &str) -> Result<Vec<u8>, String> {
    let data = value
        .split_once(',')
        .map(|(_, data)| data)
        .unwrap_or(value)
        .trim();
    if data.is_empty() {
        return Err("图片是空的".into());
    }
    let bytes = base64::engine::general_purpose::STANDARD
        .decode(data)
        .map_err(|e| e.to_string())?;
    if bytes.is_empty() {
        return Err("图片是空的".into());
    }
    if bytes.len() > 40 * 1024 * 1024 {
        return Err("参考图超过 40MB，无法保存。".into());
    }
    Ok(bytes)
}

fn image_ext(bytes: &[u8]) -> &'static str {
    if bytes.starts_with(&[0xff, 0xd8, 0xff]) {
        "jpg"
    } else if bytes.starts_with(&[0x52, 0x49, 0x46, 0x46]) {
        "webp"
    } else if bytes.starts_with(&[0x47, 0x49, 0x46]) {
        "gif"
    } else {
        "png"
    }
}

fn write_image(dir: &Path, stem: &str, data_url: &str) -> Result<String, String> {
    let bytes = decode_image(data_url)?;
    let name = format!("{stem}.{}", image_ext(&bytes));
    let path = dir.join(&name);
    if fs::read(&path).ok().as_deref() == Some(bytes.as_slice()) {
        return Ok(name);
    }
    fs::write(path, bytes).map_err(|e| format!("保存参考图失败：{e}"))?;
    Ok(name)
}

fn read_saved_workspace(root: &Path) -> Option<WorkspaceFile> {
    let text = fs::read_to_string(workspace_path_in(root)).ok()?;
    serde_json::from_str(&text).ok()
}

fn kept_image(dir: &Path, previous: Option<&str>, stem: &str) -> Option<String> {
    if let Some(file) = previous.filter(|file| !file.is_empty() && !file.contains(['/', '\\'])) {
        if dir.join(file).is_file() {
            return Some(file.to_string());
        }
    }
    for ext in ["png", "jpg", "webp", "gif"] {
        let name = format!("{stem}.{ext}");
        if dir.join(&name).is_file() {
            return Some(name);
        }
    }
    None
}

fn read_data_url(dir: &Path, file: &str) -> Option<String> {
    if file.is_empty() || file.contains(['/', '\\']) {
        return None;
    }
    let bytes = fs::read(dir.join(file)).ok()?;
    if bytes.is_empty() {
        return None;
    }
    let mime = match image_ext(&bytes) {
        "jpg" => "image/jpeg",
        "webp" => "image/webp",
        "gif" => "image/gif",
        _ => "image/png",
    };
    Some(format!(
        "data:{mime};base64,{}",
        base64::engine::general_purpose::STANDARD.encode(bytes)
    ))
}

fn safe_stem(prefix: &str, id: &str, index: usize) -> String {
    let cleaned: String = id
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || *c == '-')
        .take(64)
        .collect();
    if cleaned.is_empty() {
        format!("{prefix}-{index}")
    } else {
        format!("{prefix}-{cleaned}")
    }
}

fn write_workspace(path: &Path, body: &str) -> Result<(), String> {
    let tmp = path.with_extension("json.tmp");
    fs::write(&tmp, body).map_err(|e| e.to_string())?;
    if let Err(err) = fs::rename(&tmp, path) {
        let _ = fs::remove_file(path);
        fs::rename(&tmp, path).map_err(|_| {
            let _ = fs::remove_file(&tmp);
            err.to_string()
        })?;
    }
    Ok(())
}

#[tauri::command]
pub async fn workspace_save(payload: WorkspaceSave) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || save_workspace_in(&data_dir()?, payload))
        .await
        .map_err(|e| e.to_string())?
}

fn save_workspace_in(root: &Path, payload: WorkspaceSave) -> Result<(), String> {
    let _guard = WORKSPACE_LOCK
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    let dir = workspace_dir_in(root)?;
    let previous = read_saved_workspace(root);
    let mut keep = Vec::new();
    let i2i_file = if !payload.i2i_image.trim().is_empty() {
        let name = write_image(&dir, "i2i", &payload.i2i_image)?;
        keep.push(name.clone());
        name
    } else if payload.i2i_unchanged {
        let kept = kept_image(
            &dir,
            previous.as_ref().map(|saved| saved.i2i_file.as_str()),
            "i2i",
        )
        .unwrap_or_default();
        if !kept.is_empty() {
            keep.push(kept.clone());
        }
        kept
    } else {
        String::new()
    };
    let previous_precise: std::collections::HashMap<String, String> = previous
        .as_ref()
        .map(|saved| {
            saved
                .precise_references
                .iter()
                .map(|item| (item.id.clone(), item.file.clone()))
                .collect()
        })
        .unwrap_or_default();
    let previous_vibe: std::collections::HashMap<String, String> = previous
        .as_ref()
        .map(|saved| {
            saved
                .vibe_images
                .iter()
                .map(|item| (item.id.clone(), item.file.clone()))
                .collect()
        })
        .unwrap_or_default();
    let mut precise_references = Vec::new();
    for (index, item) in payload.precise_references.iter().enumerate() {
        let stem = safe_stem("precise", &item.id, index);
        let file = if !item.preview_url.trim().is_empty() {
            write_image(&dir, &stem, &item.preview_url)?
        } else if let Some(file) = kept_image(&dir, previous_precise.get(&item.id).map(String::as_str), &stem) {
            file
        } else {
            continue;
        };
        keep.push(file.clone());
        precise_references.push(PreciseFile {
            id: item.id.clone(),
            file,
            kind: item.kind.clone(),
            strength: item.strength,
            fidelity: item.fidelity,
            enabled: item.enabled,
        });
    }
    let mut vibe_images = Vec::new();
    for (index, item) in payload.vibe_images.iter().enumerate() {
        let stem = safe_stem("vibe", &item.id, index);
        let file = if !item.preview_url.trim().is_empty() {
            write_image(&dir, &stem, &item.preview_url)?
        } else if let Some(file) = kept_image(&dir, previous_vibe.get(&item.id).map(String::as_str), &stem) {
            file
        } else {
            continue;
        };
        keep.push(file.clone());
        vibe_images.push(VibeFile {
            id: item.id.clone(),
            file,
            info_extracted: item.info_extracted,
            strength: item.strength,
            enabled: item.enabled,
            name: item.name.clone(),
        });
    }
    let saved = WorkspaceFile {
        params: payload.params,
        characters: payload.characters,
        current_session_id: payload.current_session_id,
        i2i_strength: payload.i2i_strength,
        i2i_noise: payload.i2i_noise,
        batch_count: payload.batch_count.max(1),
        normalize_vibe: payload.normalize_vibe,
        position_custom: payload.position_custom,
        i2i_file,
        precise_references,
        vibe_images,
    };
    let body = serde_json::to_string_pretty(&saved).map_err(|e| e.to_string())?;
    write_workspace(&workspace_path_in(root), &body)?;
    if let Ok(entries) = fs::read_dir(&dir) {
        for entry in entries.flatten() {
            let name = entry.file_name().to_string_lossy().into_owned();
            if !keep.iter().any(|item| item == &name) {
                let _ = fs::remove_file(entry.path());
            }
        }
    }
    Ok(())
}

#[tauri::command]
pub async fn workspace_load() -> Result<Option<WorkspaceLoad>, String> {
    tauri::async_runtime::spawn_blocking(|| load_workspace_in(&data_dir()?))
        .await
        .map_err(|e| e.to_string())?
}

fn load_workspace_in(root: &Path) -> Result<Option<WorkspaceLoad>, String> {
    let _guard = WORKSPACE_LOCK
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    let path = workspace_path_in(root);
    if !path.exists() {
        return Ok(None);
    }
    let text = fs::read_to_string(&path).map_err(|e| format!("读取工作区失败：{e}"))?;
    let saved: WorkspaceFile =
        serde_json::from_str(&text).map_err(|e| format!("工作区文件损坏：{e}"))?;
    let dir = workspace_dir_in(root)?;
    let precise_references = saved
        .precise_references
        .into_iter()
        .filter_map(|item| {
            let preview_url = read_data_url(&dir, &item.file)?;
            Some(PreciseLoad {
                id: item.id,
                preview_url,
                kind: item.kind,
                strength: item.strength,
                fidelity: item.fidelity,
                enabled: item.enabled,
            })
        })
        .collect();
    let vibe_images = saved
        .vibe_images
        .into_iter()
        .filter_map(|item| {
            let preview_url = read_data_url(&dir, &item.file)?;
            Some(VibeLoad {
                id: item.id,
                preview_url,
                info_extracted: item.info_extracted,
                strength: item.strength,
                enabled: item.enabled,
                name: item.name,
            })
        })
        .collect();
    Ok(Some(WorkspaceLoad {
        params: saved.params,
        characters: saved.characters,
        current_session_id: saved.current_session_id,
        i2i_strength: saved.i2i_strength,
        i2i_noise: saved.i2i_noise,
        batch_count: saved.batch_count.max(1),
        normalize_vibe: saved.normalize_vibe,
        position_custom: saved.position_custom,
        i2i_image: read_data_url(&dir, &saved.i2i_file).unwrap_or_default(),
        precise_references,
        vibe_images,
    }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn workspace_roundtrip_keeps_precise_reference_and_params() {
        let root = std::env::temp_dir().join(format!(
            "nai-workspace-test-{}",
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        fs::create_dir_all(&root).unwrap();
        let png = "data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mP8z8BQDwAEhQGAhKmMIQAAAABJRU5ErkJggg==";
        save_workspace_in(
            &root,
            WorkspaceSave {
                params: json!({ "positivePrompt": "keep-me", "width": 832, "height": 1216 }),
                characters: json!([{ "prompt": "1girl" }]),
                current_session_id: "session-1".into(),
                i2i_strength: 0.7,
                i2i_noise: 0.0,
                batch_count: 1,
                normalize_vibe: true,
                position_custom: false,
                i2i_image: String::new(),
                i2i_unchanged: false,
                precise_references: vec![PreciseSave {
                    id: "ref-1".into(),
                    preview_url: png.into(),
                    kind: "character_mainoutfit".into(),
                    strength: 1.0,
                    fidelity: 1.0,
                    enabled: true,
                }],
                vibe_images: vec![],
            },
        )
        .unwrap();
        save_workspace_in(
            &root,
            WorkspaceSave {
                params: json!({ "positivePrompt": "keep-me", "width": 832, "height": 1216 }),
                characters: json!([{ "prompt": "1girl" }]),
                current_session_id: "session-1".into(),
                i2i_strength: 0.7,
                i2i_noise: 0.0,
                batch_count: 1,
                normalize_vibe: true,
                position_custom: false,
                i2i_image: String::new(),
                i2i_unchanged: false,
                precise_references: vec![PreciseSave {
                    id: "ref-1".into(),
                    preview_url: String::new(),
                    kind: "character_mainoutfit".into(),
                    strength: 0.6,
                    fidelity: 1.0,
                    enabled: true,
                }],
                vibe_images: vec![],
            },
        )
        .unwrap();
        let loaded = load_workspace_in(&root).unwrap().expect("saved workspace");
        assert_eq!(loaded.params["positivePrompt"], "keep-me");
        assert_eq!(loaded.precise_references.len(), 1);
        assert_eq!(loaded.precise_references[0].kind, "character_mainoutfit");
        assert_eq!(loaded.precise_references[0].strength, 0.6);
        assert!(loaded.precise_references[0].preview_url.starts_with("data:image/png;base64,"));
        let _ = fs::remove_dir_all(root);
    }
}
