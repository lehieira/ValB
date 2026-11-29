use crate::core::safety::validate_config_file_path;
use chrono::Utc;
use serde::{Deserialize, Deserializer, Serialize};
use std::fs;
use std::path::{Path, PathBuf};

/// Handles both JSON arrays and single JSON objects/null produced by PowerShell 5.1 ConvertTo-Json.
fn deserialize_vec_or_single<'de, D, T>(deserializer: D) -> Result<Vec<T>, D::Error>
where
    D: Deserializer<'de>,
    T: Deserialize<'de>,
{
    #[derive(Deserialize)]
    #[serde(untagged)]
    enum OneOrMany<T> {
        Null,
        Many(Vec<T>),
        One(T),
    }

    match Option::<OneOrMany<T>>::deserialize(deserializer)? {
        None | Some(OneOrMany::Null) => Ok(Vec::new()),
        Some(OneOrMany::Many(v)) => Ok(v),
        Some(OneOrMany::One(x)) => Ok(vec![x]),
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "PascalCase")]
pub struct BackupFileEntry {
    pub original_path: String,
    pub backup_file: String,
    pub was_read_only: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "PascalCase")]
pub struct RegistryValueSnapshot {
    pub path: String,
    pub name: String,
    pub key_existed: bool,
    pub existed: bool,
    pub value: Option<serde_json::Value>,
    pub kind: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "PascalCase")]
pub struct ServiceSnapshot {
    pub name: String,
    pub start_type: String,
    pub status: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "PascalCase")]
pub struct BackupManifest {
    pub schema_version: u32,
    pub scope: String,
    pub created_at_utc: String,
    #[serde(default, deserialize_with = "deserialize_vec_or_single")]
    pub files: Vec<BackupFileEntry>,
    #[serde(default, deserialize_with = "deserialize_vec_or_single")]
    pub registry_snapshots: Vec<RegistryValueSnapshot>,
    #[serde(default, deserialize_with = "deserialize_vec_or_single")]
    pub service_snapshots: Vec<ServiceSnapshot>,
}

#[derive(Debug, Clone)]
pub struct BackupSummary {
    pub folder_name: String,
    pub manifest_path: PathBuf,
    pub scope: String,
    pub created_at_utc: String,
    pub file_count: usize,
    pub reg_count: usize,
    pub service_count: usize,
}

pub fn default_backup_root() -> PathBuf {
    if let Ok(exe) = std::env::current_exe() {
        if let Some(parent) = exe.parent() {
            // If running from valb-ui/target/release or debug, prefer D:\VALB\backups if parent has backups
            let direct = parent.join("backups");
            if direct.exists() {
                return direct;
            }
            // Check 2-3 levels up (workspace root)
            let mut cursor = parent.to_path_buf();
            for _ in 0..3 {
                let candidate = cursor.join("backups");
                if candidate.exists() {
                    return candidate;
                }
                if !cursor.pop() {
                    break;
                }
            }
            return direct;
        }
    }
    PathBuf::from("backups")
}

pub fn create_backup_manifest(
    file_paths: &[PathBuf],
    backup_dir: &Path,
    scope: &str,
    registry_snapshots: Vec<RegistryValueSnapshot>,
    service_snapshots: Vec<ServiceSnapshot>,
) -> Result<PathBuf, String> {
    if scope != "user" && scope != "admin" {
        return Err(format!("Scope sao lưu không hợp lệ: '{}'", scope));
    }

    fs::create_dir_all(backup_dir)
        .map_err(|e| format!("Không thể tạo thư mục sao lưu '{}': {}", backup_dir.display(), e))?;

    let mut entries = Vec::with_capacity(file_paths.len());
    for (idx, fp) in file_paths.iter().enumerate() {
        validate_config_file_path(fp)?;
        if !fp.exists() {
            return Err(format!("Không tìm thấy file để sao lưu: '{}'", fp.display()));
        }

        let meta = fs::metadata(fp)
            .map_err(|e| format!("Không thể đọc metadata '{}': {}", fp.display(), e))?;
        let was_read_only = meta.permissions().readonly();
        let leaf = fp
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("GameUserSettings.ini");
        let backup_file = format!("file_{}_{}", idx + 1, leaf);
        let dest = backup_dir.join(&backup_file);

        fs::copy(fp, &dest)
            .map_err(|e| format!("Không thể sao chép file sao lưu '{}': {}", dest.display(), e))?;

        // Ensure archive copy is writable so cleanup/re-backups don't fail
        if let Ok(dest_meta) = fs::metadata(&dest) {
            if dest_meta.permissions().readonly() {
                let mut perms = dest_meta.permissions();
                perms.set_readonly(false);
                let _ = fs::set_permissions(&dest, perms);
            }
        }

        entries.push(BackupFileEntry {
            original_path: fp.to_string_lossy().to_string(),
            backup_file,
            was_read_only,
        });
    }

    let manifest = BackupManifest {
        schema_version: 1,
        scope: scope.to_string(),
        created_at_utc: Utc::now().to_rfc3339(),
        files: entries,
        registry_snapshots,
        service_snapshots,
    };

    let manifest_path = backup_dir.join("manifest.json");
    let json = serde_json::to_string_pretty(&manifest)
        .map_err(|e| format!("Lỗi tuần tự hóa manifest.json: {}", e))?;
    fs::write(&manifest_path, json.as_bytes())
        .map_err(|e| format!("Không thể ghi '{}': {}", manifest_path.display(), e))?;

    Ok(manifest_path)
}

pub fn load_manifest(manifest_path: &Path) -> Result<BackupManifest, String> {
    let raw = fs::read_to_string(manifest_path)
        .map_err(|e| format!("Không thể đọc bản sao lưu '{}': {}", manifest_path.display(), e))?;
    let trimmed = raw.trim_start_matches('\u{feff}');
    serde_json::from_str::<BackupManifest>(trimmed)
        .map_err(|e| format!("File manifest sao lưu bị lỗi định dạng: {}", e))
}

/// Restores all backed-up config files from `manifest.json` cleanly (handling Read-Only files).
pub fn restore_files_from_manifest(manifest_path: &Path) -> Result<BackupManifest, String> {
    let manifest = load_manifest(manifest_path)?;
    let backup_dir = manifest_path
        .parent()
        .ok_or_else(|| "Đường dẫn manifest không hợp lệ.".to_string())?;

    for entry in &manifest.files {
        let orig_path = PathBuf::from(&entry.original_path);
        validate_config_file_path(&orig_path)?;

        let src = backup_dir.join(&entry.backup_file);
        if !src.exists() {
            return Err(format!(
                "Thiếu file sao lưu '{}' trong thư mục backup.",
                src.display()
            ));
        }

        if let Some(parent) = orig_path.parent() {
            fs::create_dir_all(parent).map_err(|e| {
                format!("Không thể tạo thư mục đích '{}': {}", parent.display(), e)
            })?;
        }

        if orig_path.exists() {
            if let Ok(meta) = fs::metadata(&orig_path) {
                if meta.permissions().readonly() {
                    let mut perms = meta.permissions();
                    perms.set_readonly(false);
                    fs::set_permissions(&orig_path, perms).map_err(|e| {
                        format!("Không thể gỡ Read-Only trước khi khôi phục '{}': {}", orig_path.display(), e)
                    })?;
                }
            }
        }

        fs::copy(&src, &orig_path).map_err(|e| {
            format!("Không thể khôi phục '{}': {}", orig_path.display(), e)
        })?;

        let meta = fs::metadata(&orig_path)
            .map_err(|e| format!("Lỗi kiểm tra file sau khôi phục: {}", e))?;
        let mut perms = meta.permissions();
        perms.set_readonly(entry.was_read_only);
        fs::set_permissions(&orig_path, perms)
            .map_err(|e| format!("Lỗi đặt lại quyền Read-Only: {}", e))?;
    }

    Ok(manifest)
}

pub fn list_backups(backup_root: &Path) -> Result<Vec<BackupSummary>, String> {
    if !backup_root.exists() {
        return Ok(Vec::new());
    }
    let mut list = Vec::new();
    let entries = fs::read_dir(backup_root)
        .map_err(|e| format!("Không thể đọc thư mục sao lưu '{}': {}", backup_root.display(), e))?;

    for entry in entries.flatten() {
        let path = entry.path();
        if !path.is_dir() {
            continue;
        }
        let manifest_path = path.join("manifest.json");
        if !manifest_path.exists() {
            continue;
        }
        if let Ok(m) = load_manifest(&manifest_path) {
            list.push(BackupSummary {
                folder_name: entry.file_name().to_string_lossy().to_string(),
                manifest_path,
                scope: m.scope,
                created_at_utc: m.created_at_utc,
                file_count: m.files.len(),
                reg_count: m.registry_snapshots.len(),
                service_count: m.service_snapshots.len(),
            });
        }
    }

    list.sort_by(|a, b| b.folder_name.cmp(&a.folder_name));
    Ok(list)
}
