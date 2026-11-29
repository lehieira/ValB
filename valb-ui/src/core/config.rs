use crate::core::safety::validate_config_file_path;
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum OptimizationProfile {
    CompetitiveBalanced,
    UltraMaxFps,
    Custom,
}

impl OptimizationProfile {
    pub fn label(self) -> &'static str {
        match self {
            OptimizationProfile::CompetitiveBalanced => "Competitive Max FPS (Cân bằng nhìn rõ địch)",
            OptimizationProfile::UltraMaxFps => "Ultra Max FPS (Tối đa tuyệt đối — All 0)",
            OptimizationProfile::Custom => "Tùy chỉnh thủ công (Custom)",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ScalabilitySettings {
    pub view_distance: u8,
    pub anti_aliasing: u8,
    pub shadow: u8,
    pub global_illumination: u8,
    pub reflection: u8,
    pub post_process: u8,
    pub texture: u8,
    pub effects: u8,
    pub foliage: u8,
    pub shading: u8,
}

impl ScalabilitySettings {
    pub fn from_profile(profile: OptimizationProfile) -> Self {
        match profile {
            OptimizationProfile::CompetitiveBalanced => Self {
                view_distance: 1,
                anti_aliasing: 0,
                shadow: 0,
                global_illumination: 0,
                reflection: 0,
                post_process: 0,
                texture: 0,
                effects: 0,
                foliage: 0,
                shading: 0,
            },
            OptimizationProfile::UltraMaxFps => Self {
                view_distance: 0,
                anti_aliasing: 0,
                shadow: 0,
                global_illumination: 0,
                reflection: 0,
                post_process: 0,
                texture: 0,
                effects: 0,
                foliage: 0,
                shading: 0,
            },
            OptimizationProfile::Custom => Self::from_profile(OptimizationProfile::CompetitiveBalanced),
        }
    }

    pub fn ordered_pairs(&self) -> [(&'static str, u8); 10] {
        [
            ("sg.ViewDistanceQuality", self.view_distance.min(3)),
            ("sg.AntiAliasingQuality", self.anti_aliasing.min(3)),
            ("sg.ShadowQuality", self.shadow.min(3)),
            ("sg.GlobalIlluminationQuality", self.global_illumination.min(3)),
            ("sg.ReflectionQuality", self.reflection.min(3)),
            ("sg.PostProcessQuality", self.post_process.min(3)),
            ("sg.TextureQuality", self.texture.min(3)),
            ("sg.EffectsQuality", self.effects.min(3)),
            ("sg.FoliageQuality", self.foliage.min(3)),
            ("sg.ShadingQuality", self.shading.min(3)),
        ]
    }

    /// Returns true when all heavy GPU/CPU scalability groups are at 0 and view distance <= 1.
    pub fn is_optimized_for_fps(&self) -> bool {
        self.view_distance <= 1
            && self.anti_aliasing == 0
            && self.shadow == 0
            && self.global_illumination == 0
            && self.reflection == 0
            && self.post_process == 0
            && self.texture == 0
            && self.effects == 0
            && self.foliage == 0
            && self.shading == 0
    }
}

/// Safely updates ONLY the `[ScalabilityGroups]` section in `GameUserSettings.ini`.
/// Preserves resolution, monitor ID, VSync, Fullscreen mode, and all other INI sections verbatim.
/// Strictly idempotent and outputs UTF-8 (no BOM) with CRLF line endings for Unreal Engine 5.
pub fn optimize_game_user_settings_content(
    content: &str,
    settings: &ScalabilitySettings,
) -> Result<String, String> {
    if content.trim().is_empty() {
        return Err("Nội dung GameUserSettings.ini không được rỗng.".to_string());
    }

    let normalized = content.replace("\r\n", "\n").replace('\r', "\n");
    let mut lines: Vec<&str> = normalized.split('\n').collect();
    while matches!(lines.last(), Some(l) if l.is_empty()) {
        lines.pop();
    }

    let ordered = settings.ordered_pairs();
    let target_map: HashMap<String, (&'static str, u8)> = ordered
        .iter()
        .map(|&(k, v)| (k.to_lowercase(), (k, v)))
        .collect();

    let mut output: Vec<String> = Vec::with_capacity(lines.len() + 14);
    let mut in_scalability = false;
    let mut found_scalability = false;
    let mut written_keys: HashSet<String> = HashSet::new();

    let flush_missing = |out: &mut Vec<String>, written: &mut HashSet<String>| {
        for &(k, v) in &ordered {
            let lower = k.to_lowercase();
            if !written.contains(&lower) {
                out.push(format!("{k}={v}"));
                written.insert(lower);
            }
        }
    };

    for line in lines {
        let trimmed = line.trim();
        if trimmed.starts_with('[') && trimmed.ends_with(']') && trimmed.len() >= 2 {
            let sec_name = trimmed[1..trimmed.len() - 1].trim();
            if in_scalability {
                let mut trailing_blanks = 0usize;
                while matches!(output.last(), Some(l) if l.is_empty()) {
                    output.pop();
                    trailing_blanks += 1;
                }
                flush_missing(&mut output, &mut written_keys);
                for _ in 0..trailing_blanks {
                    output.push(String::new());
                }
                in_scalability = false;
            }

            if sec_name.eq_ignore_ascii_case("ScalabilityGroups") {
                if !found_scalability {
                    found_scalability = true;
                    in_scalability = true;
                    output.push("[ScalabilityGroups]".to_string());
                } else {
                    in_scalability = true;
                }
                continue;
            }

            output.push(line.to_string());
            continue;
        }

        if in_scalability {
            if let Some((raw_key, _)) = line.split_once('=') {
                let key_lower = raw_key.trim().to_lowercase();
                if let Some(&(canonical_key, target_val)) = target_map.get(&key_lower) {
                    if !written_keys.contains(&key_lower) {
                        output.push(format!("{canonical_key}={target_val}"));
                        written_keys.insert(key_lower);
                    }
                    continue;
                }
            }
            output.push(line.to_string());
            continue;
        }

        output.push(line.to_string());
    }

    if in_scalability {
        while matches!(output.last(), Some(l) if l.is_empty()) {
            output.pop();
        }
        flush_missing(&mut output, &mut written_keys);
    } else if !found_scalability {
        output.push(String::new());
        output.push("[ScalabilityGroups]".to_string());
        flush_missing(&mut output, &mut written_keys);
    }

    let mut result = output.join("\r\n");
    result.push_str("\r\n");
    Ok(result)
}

/// Parses existing `[ScalabilityGroups]` from `GameUserSettings.ini` if present.
pub fn parse_scalability_from_content(content: &str) -> Option<ScalabilitySettings> {
    let mut in_sec = false;
    let mut found_any = false;
    let mut s = ScalabilitySettings {
        view_distance: 3,
        anti_aliasing: 3,
        shadow: 3,
        global_illumination: 3,
        reflection: 3,
        post_process: 3,
        texture: 3,
        effects: 3,
        foliage: 3,
        shading: 3,
    };

    for raw_line in content.lines() {
        let trimmed = raw_line.trim();
        if trimmed.starts_with('[') && trimmed.ends_with(']') {
            let sec = trimmed[1..trimmed.len() - 1].trim();
            in_sec = sec.eq_ignore_ascii_case("ScalabilityGroups");
            continue;
        }
        if !in_sec {
            continue;
        }
        if let Some((k, v)) = trimmed.split_once('=') {
            if let Ok(num) = v.trim().parse::<u8>() {
                found_any = true;
                match k.trim().to_lowercase().as_str() {
                    "sg.viewdistancequality" => s.view_distance = num.min(3),
                    "sg.antialiasingquality" => s.anti_aliasing = num.min(3),
                    "sg.shadowquality" => s.shadow = num.min(3),
                    "sg.globalilluminationquality" => s.global_illumination = num.min(3),
                    "sg.reflectionquality" => s.reflection = num.min(3),
                    "sg.postprocessquality" => s.post_process = num.min(3),
                    "sg.texturequality" => s.texture = num.min(3),
                    "sg.effectsquality" => s.effects = num.min(3),
                    "sg.foliagequality" => s.foliage = num.min(3),
                    "sg.shadingquality" => s.shading = num.min(3),
                    _ => {}
                }
            }
        }
    }

    if found_any {
        Some(s)
    } else {
        None
    }
}

/// Discovers active `GameUserSettings.ini` files under `%LOCALAPPDATA%\VALORANT\Saved\Config`.
pub fn discover_valorant_config_paths() -> Vec<PathBuf> {
    let Some(local_app_data) = std::env::var_os("LOCALAPPDATA") else {
        return Vec::new();
    };
    let root = PathBuf::from(local_app_data)
        .join("VALORANT")
        .join("Saved")
        .join("Config");
    if !root.exists() {
        return Vec::new();
    }

    let mut results = Vec::new();
    collect_game_user_settings(&root, &mut results, 0);
    // Prioritize account-specific config first (longest path / most recently modified)
    results.sort_by(|a, b| {
        let ma = fs::metadata(a).and_then(|m| m.modified()).ok();
        let mb = fs::metadata(b).and_then(|m| m.modified()).ok();
        mb.cmp(&ma)
    });
    results
}

fn collect_game_user_settings(dir: &Path, out: &mut Vec<PathBuf>, depth: usize) {
    if depth > 4 {
        return;
    }
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            let name_lower = entry.file_name().to_string_lossy().to_lowercase();
            if name_lower == "crashreportclient" {
                continue;
            }
            collect_game_user_settings(&path, out, depth + 1);
        } else if validate_config_file_path(&path).is_ok() {
            out.push(path);
        }
    }
}

/// Resolves the installed `VALORANT-Win64-Shipping.exe` path cleanly (read-only).
pub fn resolve_valorant_exe_path() -> Option<PathBuf> {
    let meta = Path::new(r"C:\ProgramData\Riot Games\Metadata\valorant.live\valorant.live.product_settings.yaml");
    if let Ok(text) = fs::read_to_string(meta) {
        for line in text.lines() {
            let trimmed = line.trim();
            if let Some(rest) = trimmed.strip_prefix("product_install_full_path:") {
                let raw = rest.trim().trim_matches('"').replace('/', "\\");
                let candidate = PathBuf::from(raw)
                    .join("ShooterGame")
                    .join("Binaries")
                    .join("Win64")
                    .join("VALORANT-Win64-Shipping.exe");
                if candidate.exists() {
                    return Some(candidate);
                }
            }
        }
    }

    for drive in ['E', 'C', 'D', 'F'] {
        let candidate = PathBuf::from(format!(
            r"{drive}:\Riot Games\VALORANT\live\ShooterGame\Binaries\Win64\VALORANT-Win64-Shipping.exe"
        ));
        if candidate.exists() {
            return Some(candidate);
        }
    }
    None
}

pub fn is_any_config_read_only(paths: &[PathBuf]) -> bool {
    paths.iter().any(|p| {
        fs::metadata(p)
            .map(|m| m.permissions().readonly())
            .unwrap_or(false)
    })
}

pub fn set_configs_read_only(paths: &[PathBuf], lock: bool) -> Result<usize, String> {
    let mut updated = 0usize;
    for path in paths {
        validate_config_file_path(path)?;
        let meta = fs::metadata(path)
            .map_err(|e| format!("Không thể đọc thuộc tính '{}': {}", path.display(), e))?;
        let mut perms = meta.permissions();
        perms.set_readonly(lock);
        fs::set_permissions(path, perms)
            .map_err(|e| format!("Không thể đổi trạng thái Read-Only '{}': {}", path.display(), e))?;
        updated += 1;
    }
    Ok(updated)
}
