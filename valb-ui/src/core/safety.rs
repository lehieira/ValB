use std::path::Path;
use sysinfo::{ProcessRefreshKind, ProcessesToUpdate, System};

const ALLOWED_SERVICES: &[&str] = &["sysmain", "wsearch"];

/// Processes that MUST NEVER be touched (closed or reprioritized) by VALB.
/// Includes Riot Vanguard, VALORANT, Riot Client, VALB itself, and core Windows/GPU processes.
const PROTECTED_PROCESSES: &[&str] = &[
    // Riot Vanguard & VALORANT (100% hands-off for Anti-Ban safety)
    "vgc.exe",
    "vgk.sys",
    "vgtray.exe",
    "valorant.exe",
    "valorant-win64-shipping.exe",
    "riotclientservices.exe",
    "riotclientux.exe",
    "riotclientuxrender.exe",
    "riotclientcrashhandler.exe",
    "unrealcefsubprocess.exe",
    // VALB itself
    "valb-optimizer.exe",
    // Windows critical system & audio/graphics processes
    "system",
    "system idle process",
    "registry",
    "memory compression",
    "smss.exe",
    "csrss.exe",
    "wininit.exe",
    "winlogon.exe",
    "services.exe",
    "lsass.exe",
    "svchost.exe",
    "dwm.exe",
    "explorer.exe",
    "fontdrvhost.exe",
    "sihost.exe",
    "taskhostw.exe",
    "runtimebroker.exe",
    "audiodg.exe",
    "conhost.exe",
    "ctfmon.exe",
    "spoolsv.exe",
    "msmpeng.exe",
    "mpdefendercoreservice.exe",
    "nissrv.exe",
    "securityhealthservice.exe",
    "securityhealthsystray.exe",
    "searchindexer.exe",
    "searchapp.exe",
    "searchhost.exe",
    "startmenuexperiencehost.exe",
    "shellexperiencehost.exe",
    "textinputhost.exe",
    "applicationframehost.exe",
    "dllhost.exe",
    "dashost.exe",
    "wudfhost.exe",
    "wmiprvse.exe",
    "unsecapp.exe",
    "smartscreen.exe",
    "lsaiso.exe",
    "nvdisplay.container.exe",
    "nvcontainer.exe",
    "nvidia share.exe",
    "nvoawrappercache.exe",
    "unikeynt.exe",
];

/// Strictly validates that a target config path is an official VALORANT user GameUserSettings.ini
/// located under VALORANT\Saved\Config (never RiotUserSettings.ini and never game install files).
pub fn validate_config_file_path(path: &Path) -> Result<(), String> {
    let file_name = path
        .file_name()
        .and_then(|n| n.to_str())
        .ok_or_else(|| "Đường dẫn file cấu hình không hợp lệ.".to_string())?;

    if !file_name.eq_ignore_ascii_case("GameUserSettings.ini") {
        return Err(format!(
            "Chặn an toàn: Chỉ cho phép chỉnh sửa GameUserSettings.ini (từ chối '{}', bảo vệ tuyệt đối RiotUserSettings.ini và file game).",
            file_name
        ));
    }

    let normalized = path.to_string_lossy().replace('/', "\\").to_lowercase();

    if normalized.contains("\\shootergame\\") || normalized.contains("\\content\\paks\\") {
        return Err(
            "Chặn an toàn Anti-Ban: Tuyệt đối cấm chỉnh sửa bất kỳ file nào bên trong thư mục cài đặt game VALORANT."
                .to_string(),
        );
    }

    if normalized.contains("\\crashreportclient\\") {
        return Err("Bỏ qua file CrashReportClient.".to_string());
    }

    if !normalized.contains("\\valorant\\saved\\config\\") {
        return Err(format!(
            "Chặn an toàn: Đường dẫn '{}' không nằm trong thư mục người dùng VALORANT\\Saved\\Config.",
            path.display()
        ));
    }

    Ok(())
}

/// Strictly validates that a cache cleanup target is ONLY a safe disposable user cache/log directory
/// directly inside `...\VALORANT\Saved\` (`webcache*`, `Logs`, `Crashes`).
/// NEVER permits touching `Config`, `GameUserSettings.ini`, `RiotUserSettings.ini`, or game install directories.
pub fn validate_cache_cleanup_path(path: &Path) -> Result<(), String> {
    let normalized = path.to_string_lossy().replace('/', "\\").to_lowercase();
    if normalized.contains("\\shootergame\\") || normalized.contains("\\content\\paks\\") {
        return Err(
            "Chặn an toàn Anti-Ban: Tuyệt đối không xóa dữ liệu bên trong thư mục cài đặt game VALORANT."
                .to_string(),
        );
    }

    let Some(parent) = path.parent() else {
        return Err("Đường dẫn cache không hợp lệ.".to_string());
    };
    let parent_norm = parent
        .to_string_lossy()
        .replace('/', "\\")
        .trim_end_matches('\\')
        .to_lowercase();
    if !parent_norm.ends_with("\\valorant\\saved") {
        return Err(format!(
            "Chặn an toàn: Chỉ cho phép dọn thư mục cache con trực tiếp trong VALORANT\\Saved (từ chối '{}').",
            path.display()
        ));
    }

    let leaf = path
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("")
        .to_lowercase();
    let allowed = leaf.starts_with("webcache") || leaf == "logs" || leaf == "crashes";
    if !allowed {
        return Err(format!(
            "Chặn an toàn: Thư mục '{}' không nằm trong danh sách cache an toàn (chỉ cho phép webcache*, Logs, Crashes; bảo vệ tuyệt đối Config).",
            leaf
        ));
    }

    Ok(())
}

/// Strictly validates that a Windows service is in the safe non-security whitelist.
/// Never allows touching Riot Vanguard (vgc/vgk), Windows Defender, or display drivers.
pub fn validate_service_name(service_name: &str) -> Result<(), String> {
    let trimmed = service_name.trim();
    if trimmed.is_empty() {
        return Err("Tên dịch vụ không được rỗng.".to_string());
    }
    let lower = trimmed.to_lowercase();
    if ALLOWED_SERVICES.contains(&lower.as_str()) {
        Ok(())
    } else {
        Err(format!(
            "Chặn an toàn: Dịch vụ '{}' không nằm trong danh sách cho phép (chỉ cho phép SysMain, WSearch; bảo vệ tuyệt đối Riot Vanguard & hệ thống).",
            trimmed
        ))
    }
}

pub fn is_protected_process(process_name: &str) -> bool {
    let lower = process_name.trim().to_lowercase();
    if lower.is_empty() {
        return true;
    }
    let with_exe = if lower.ends_with(".exe") || lower.ends_with(".sys") {
        lower.clone()
    } else {
        format!("{lower}.exe")
    };

    if PROTECTED_PROCESSES.contains(&lower.as_str())
        || PROTECTED_PROCESSES.contains(&with_exe.as_str())
    {
        return true;
    }

    // Extra defensive prefix guard for any Riot/Vanguard binary
    lower.starts_with("vg") && (lower.contains("tray") || lower == "vgc" || lower == "vgc.exe" || lower == "vgk.sys")
        || lower.contains("valorant")
        || lower.contains("riotclient")
        || lower.contains("vanguard")
}

pub fn validate_booster_target_process(process_name: &str) -> Result<(), String> {
    let trimmed = process_name.trim();
    if trimmed.is_empty() {
        return Err("Tên tiến trình không được rỗng.".to_string());
    }
    if is_protected_process(trimmed) {
        return Err(format!(
            "Chặn an toàn Anti-Ban: Tiến trình '{}' được bảo vệ (hệ thống / Riot / Vanguard) và không bao giờ bị can thiệp.",
            trimmed
        ));
    }
    Ok(())
}

/// Read-only check whether VALORANT is currently running.
/// Used to block editing GameUserSettings.ini while the game is open.
pub fn is_valorant_running() -> bool {
    let mut sys = System::new();
    sys.refresh_processes_specifics(ProcessesToUpdate::All, ProcessRefreshKind::new());
    sys.processes().values().any(|p| {
        let name = p.name().to_string_lossy().to_lowercase();
        name == "valorant-win64-shipping.exe" || name == "valorant.exe"
    })
}
