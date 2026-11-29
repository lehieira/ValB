use crate::core::backup::{
    create_backup_manifest, load_manifest, restore_files_from_manifest, RegistryValueSnapshot,
    ServiceSnapshot,
};
use crate::core::config::{
    discover_valorant_config_paths, optimize_game_user_settings_content, resolve_valorant_exe_path,
    ScalabilitySettings,
};
use crate::core::safety::{
    is_protected_process, is_valorant_running, validate_booster_target_process,
    validate_cache_cleanup_path, validate_config_file_path, validate_service_name,
};
use chrono::Local;
use serde_json::Value;
use std::collections::HashMap;
use std::ffi::OsStr;
use std::fs;
use std::os::windows::ffi::OsStrExt;
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use sysinfo::{ProcessRefreshKind, ProcessesToUpdate, System};
use windows_sys::Win32::Foundation::{CloseHandle, HANDLE};
use windows_sys::Win32::Security::{GetTokenInformation, TokenElevation, TOKEN_ELEVATION, TOKEN_QUERY};
use windows_sys::Win32::System::Threading::{
    GetCurrentProcess, OpenProcess, OpenProcessToken, SetPriorityClass, TerminateProcess,
    BELOW_NORMAL_PRIORITY_CLASS, PROCESS_SET_INFORMATION, PROCESS_TERMINATE,
};
use windows_sys::Win32::UI::Shell::ShellExecuteW;
use windows_sys::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;
use winreg::enums::{HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE, KEY_READ, KEY_WRITE};
use winreg::{RegKey, RegValue};

const CREATE_NO_WINDOW: u32 = 0x0800_0000;

#[derive(Debug, Clone)]
pub struct ApplyReport {
    pub backup_manifest: PathBuf,
    pub actions_applied: Vec<String>,
    pub notes: Vec<String>,
}

#[derive(Debug, Clone)]
pub struct BoosterProcessGroup {
    pub process_name: String,
    pub instance_count: usize,
    pub total_ram_mb: f64,
    pub total_cpu_pct: f32,
    pub pids: Vec<u32>,
}

pub fn run_hidden_command(program: &str, args: &[&str]) -> Result<String, String> {
    let output = Command::new(program)
        .args(args)
        .creation_flags(CREATE_NO_WINDOW)
        .output()
        .map_err(|e| format!("Không thể chạy '{}': {}", program, e))?;

    let stdout = String::from_utf8_lossy(&output.stdout).to_string();
    let stderr = String::from_utf8_lossy(&output.stderr).to_string();
    if output.status.success() {
        Ok(stdout)
    } else {
        Err(format!(
            "Lệnh '{}' trả mã lỗi ({}): {}",
            program,
            output.status.code().unwrap_or(-1),
            if stderr.trim().is_empty() {
                stdout.trim()
            } else {
                stderr.trim()
            }
        ))
    }
}

/// Checks if the current process holds Windows Administrator privileges via Win32 TokenElevation.
pub fn is_administrator() -> bool {
    unsafe {
        let mut token: HANDLE = std::ptr::null_mut();
        if OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut token) == 0 {
            return false;
        }
        let mut elevation = TOKEN_ELEVATION { TokenIsElevated: 0 };
        let mut return_len: u32 = 0;
        let ok = GetTokenInformation(
            token,
            TokenElevation,
            &mut elevation as *mut _ as *mut _,
            std::mem::size_of::<TOKEN_ELEVATION>() as u32,
            &mut return_len,
        );
        CloseHandle(token);
        ok != 0 && elevation.TokenIsElevated != 0
    }
}

fn to_wide_null(s: &str) -> Vec<u16> {
    OsStr::new(s).encode_wide().chain(std::iter::once(0)).collect()
}

/// Triggers a standard Windows UAC prompt to relaunch VALB with Administrator privileges.
pub fn relaunch_as_administrator() -> Result<(), String> {
    let exe = std::env::current_exe()
        .map_err(|e| format!("Không thể xác định đường dẫn ứng dụng: {}", e))?;
    let exe_str = exe.to_string_lossy();
    let verb = to_wide_null("runas");
    let file = to_wide_null(&exe_str);
    let cwd = exe
        .parent()
        .map(|p| to_wide_null(&p.to_string_lossy()))
        .unwrap_or_else(|| to_wide_null(""));

    let res = unsafe {
        ShellExecuteW(
            std::ptr::null_mut(),
            verb.as_ptr(),
            file.as_ptr(),
            std::ptr::null(),
            cwd.as_ptr(),
            SW_SHOWNORMAL,
        )
    };
    if (res as isize) <= 32 {
        return Err("Người dùng đã hủy hoặc không thể mở hộp thoại UAC Administrator.".to_string());
    }
    Ok(())
}

fn parse_hive_and_subkey(reg_path: &str) -> Result<(RegKey, String), String> {
    if let Some(sub) = reg_path
        .strip_prefix("HKCU:\\")
        .or_else(|| reg_path.strip_prefix("HKCU\\"))
    {
        Ok((RegKey::predef(HKEY_CURRENT_USER), sub.to_string()))
    } else if let Some(sub) = reg_path
        .strip_prefix("HKLM:\\")
        .or_else(|| reg_path.strip_prefix("HKLM\\"))
    {
        Ok((RegKey::predef(HKEY_LOCAL_MACHINE), sub.to_string()))
    } else {
        Err(format!("Hive Registry không được hỗ trợ: '{}'", reg_path))
    }
}

pub fn snapshot_registry_value(reg_path: &str, name: &str) -> RegistryValueSnapshot {
    let Ok((root, subkey)) = parse_hive_and_subkey(reg_path) else {
        return RegistryValueSnapshot {
            path: reg_path.to_string(),
            name: name.to_string(),
            key_existed: false,
            existed: false,
            value: None,
            kind: None,
        };
    };

    match root.open_subkey_with_flags(&subkey, KEY_READ) {
        Ok(key) => match key.get_raw_value(name) {
            Ok(raw) => {
                let (val_json, kind_str) = reg_value_to_json(&raw);
                RegistryValueSnapshot {
                    path: reg_path.to_string(),
                    name: name.to_string(),
                    key_existed: true,
                    existed: true,
                    value: Some(val_json),
                    kind: Some(kind_str),
                }
            }
            Err(_) => RegistryValueSnapshot {
                path: reg_path.to_string(),
                name: name.to_string(),
                key_existed: true,
                existed: false,
                value: None,
                kind: None,
            },
        },
        Err(_) => RegistryValueSnapshot {
            path: reg_path.to_string(),
            name: name.to_string(),
            key_existed: false,
            existed: false,
            value: None,
            kind: None,
        },
    }
}

fn reg_value_to_json(raw: &RegValue) -> (Value, String) {
    use winreg::enums::RegType;
    match raw.vtype {
        RegType::REG_DWORD if raw.bytes.len() >= 4 => {
            let v = u32::from_le_bytes([raw.bytes[0], raw.bytes[1], raw.bytes[2], raw.bytes[3]]);
            (Value::from(v), "DWord".to_string())
        }
        RegType::REG_QWORD if raw.bytes.len() >= 8 => {
            let v = u64::from_le_bytes([
                raw.bytes[0],
                raw.bytes[1],
                raw.bytes[2],
                raw.bytes[3],
                raw.bytes[4],
                raw.bytes[5],
                raw.bytes[6],
                raw.bytes[7],
            ]);
            (Value::from(v), "QWord".to_string())
        }
        _ => {
            // Decode UTF-16LE string cleanly
            let u16s: Vec<u16> = raw
                .bytes
                .chunks_exact(2)
                .map(|c| u16::from_le_bytes([c[0], c[1]]))
                .take_while(|&ch| ch != 0)
                .collect();
            let s = String::from_utf16_lossy(&u16s);
            (Value::from(s), "String".to_string())
        }
    }
}

pub fn restore_registry_snapshot(snap: &RegistryValueSnapshot) -> Result<(), String> {
    let (root, subkey) = parse_hive_and_subkey(&snap.path)?;
    if !snap.existed {
        if let Ok(key) = root.open_subkey_with_flags(&subkey, KEY_WRITE) {
            let _ = key.delete_value(&snap.name);
        }
        return Ok(());
    }

    let (key, _) = root
        .create_subkey(&subkey)
        .map_err(|e| format!("Không thể mở khóa Registry '{}': {}", snap.path, e))?;

    let kind = snap.kind.as_deref().unwrap_or("String");
    match kind {
        "DWord" => {
            let num: u32 = match &snap.value {
                Some(Value::Number(n)) => {
                    if let Some(u) = n.as_u64() {
                        u as u32
                    } else if let Some(i) = n.as_i64() {
                        i as u32
                    } else {
                        0
                    }
                }
                _ => 0,
            };
            key.set_value(&snap.name, &num)
                .map_err(|e| format!("Lỗi khôi phục DWORD '{}': {}", snap.name, e))?;
        }
        "QWord" => {
            let num = snap
                .value
                .as_ref()
                .and_then(|v| v.as_u64())
                .unwrap_or(0);
            key.set_value(&snap.name, &num)
                .map_err(|e| format!("Lỗi khôi phục QWORD '{}': {}", snap.name, e))?;
        }
        _ => {
            let text = snap
                .value
                .as_ref()
                .and_then(|v| v.as_str())
                .unwrap_or("");
            key.set_value(&snap.name, &text)
                .map_err(|e| format!("Lỗi khôi phục chuỗi '{}': {}", snap.name, e))?;
        }
    }
    Ok(())
}

pub fn read_reg_dword(reg_path: &str, name: &str) -> Option<u32> {
    let (root, subkey) = parse_hive_and_subkey(reg_path).ok()?;
    let key = root.open_subkey_with_flags(&subkey, KEY_READ).ok()?;
    key.get_value::<u32, _>(name).ok()
}

pub fn read_reg_string(reg_path: &str, name: &str) -> Option<String> {
    let (root, subkey) = parse_hive_and_subkey(reg_path).ok()?;
    let key = root.open_subkey_with_flags(&subkey, KEY_READ).ok()?;
    key.get_value::<String, _>(name).ok()
}

pub fn query_service_snapshot(service_name: &str) -> Option<ServiceSnapshot> {
    let qc = run_hidden_command("sc", &["qc", service_name]).ok()?;
    let start_type = if qc.contains("AUTO_START") {
        "Automatic"
    } else if qc.contains("DEMAND_START") {
        "Manual"
    } else if qc.contains("DISABLED") {
        "Disabled"
    } else {
        "Manual"
    };

    let q = run_hidden_command("sc", &["query", service_name]).unwrap_or_default();
    let status = if q.contains("RUNNING") {
        "Running"
    } else {
        "Stopped"
    };

    Some(ServiceSnapshot {
        name: service_name.to_string(),
        start_type: start_type.to_string(),
        status: status.to_string(),
    })
}

/// Applies all 100% safe User-level Valorant FPS optimizations with automatic backup-before-write.
pub fn apply_user_optimizations(
    settings: &ScalabilitySettings,
    lock_read_only: bool,
    backup_root: &Path,
) -> Result<ApplyReport, String> {
    if is_valorant_running() {
        return Err(
            "VALORANT đang chạy! Hãy tắt game hoàn toàn trước khi áp dụng để đảm bảo an toàn và tránh game ghi đè file config."
                .to_string(),
        );
    }

    let config_paths = discover_valorant_config_paths();
    if config_paths.is_empty() {
        return Err(
            "Không tìm thấy file GameUserSettings.ini trong %LOCALAPPDATA%\\VALORANT\\Saved\\Config. Hãy mở game ít nhất 1 lần."
                .to_string(),
        );
    }

    let val_exe = resolve_valorant_exe_path();
    let gamebar_path = r"HKCU:\Software\Microsoft\GameBar";
    let gamedvr_store = r"HKCU:\System\GameConfigStore";
    let gamedvr_app = r"HKCU:\Software\Microsoft\Windows\CurrentVersion\GameDVR";
    let gpu_pref_path = r"HKCU:\Software\Microsoft\DirectX\UserGpuPreferences";
    let compat_layers_path = r"HKCU:\Software\Microsoft\Windows NT\CurrentVersion\AppCompatFlags\Layers";

    let mut snaps = vec![
        snapshot_registry_value(gamebar_path, "AutoGameModeEnabled"),
        snapshot_registry_value(gamebar_path, "AllowAutoGameMode"),
        snapshot_registry_value(gamedvr_store, "GameDVR_Enabled"),
        snapshot_registry_value(gamedvr_app, "AppCaptureEnabled"),
    ];
    if let Some(ref exe) = val_exe {
        let exe_str = exe.to_string_lossy();
        snaps.push(snapshot_registry_value(gpu_pref_path, &exe_str));
        snaps.push(snapshot_registry_value(compat_layers_path, &exe_str));
    }

    let stamp = Local::now().format("%Y%m%d-%H%M%S");
    let backup_dir = backup_root.join(format!("user-{stamp}"));
    let manifest_path =
        create_backup_manifest(&config_paths, &backup_dir, "user", snaps, Vec::new())?;

    let mut actions = Vec::new();
    let mut notes = Vec::new();

    // 1. Update GameUserSettings.ini files
    for cfg in &config_paths {
        validate_config_file_path(cfg)?;
        if let Ok(meta) = fs::metadata(cfg) {
            if meta.permissions().readonly() {
                let mut p = meta.permissions();
                p.set_readonly(false);
                fs::set_permissions(cfg, p)
                    .map_err(|e| format!("Không thể mở khóa ghi '{}': {}", cfg.display(), e))?;
            }
        }
        let raw = fs::read_to_string(cfg)
            .map_err(|e| format!("Không thể đọc '{}': {}", cfg.display(), e))?;
        let updated = optimize_game_user_settings_content(&raw, settings)?;
        fs::write(cfg, updated.as_bytes())
            .map_err(|e| format!("Không thể ghi '{}': {}", cfg.display(), e))?;

        if lock_read_only {
            let meta = fs::metadata(cfg)
                .map_err(|e| format!("Lỗi đọc metadata '{}': {}", cfg.display(), e))?;
            let mut p = meta.permissions();
            p.set_readonly(true);
            fs::set_permissions(cfg, p)
                .map_err(|e| format!("Không thể khóa Read-Only '{}': {}", cfg.display(), e))?;
        }
    }
    actions.push(format!(
        "Đã tối ưu {} file GameUserSettings.ini (ViewDistance={}, Read-Only={}).",
        config_paths.len(),
        settings.view_distance,
        if lock_read_only { "Bật" } else { "Tắt" }
    ));

    // 2. Windows Game Mode ON
    let hkcu = RegKey::predef(HKEY_CURRENT_USER);
    let (gb_key, _) = hkcu
        .create_subkey(r"Software\Microsoft\GameBar")
        .map_err(|e| format!("Không thể mở khóa GameBar: {}", e))?;
    gb_key
        .set_value("AutoGameModeEnabled", &1u32)
        .map_err(|e| format!("Lỗi bật AutoGameModeEnabled: {}", e))?;
    gb_key
        .set_value("AllowAutoGameMode", &1u32)
        .map_err(|e| format!("Lỗi bật AllowAutoGameMode: {}", e))?;
    actions.push("Đã bật Windows Game Mode (AutoGameModeEnabled=1).".to_string());

    // 3. GameDVR / Background Recording OFF
    let (dvr_store, _) = hkcu
        .create_subkey(r"System\GameConfigStore")
        .map_err(|e| format!("Không thể mở GameConfigStore: {}", e))?;
    dvr_store
        .set_value("GameDVR_Enabled", &0u32)
        .map_err(|e| format!("Lỗi tắt GameDVR_Enabled: {}", e))?;
    let (dvr_app, _) = hkcu
        .create_subkey(r"Software\Microsoft\Windows\CurrentVersion\GameDVR")
        .map_err(|e| format!("Không thể mở GameDVR: {}", e))?;
    dvr_app
        .set_value("AppCaptureEnabled", &0u32)
        .map_err(|e| format!("Lỗi tắt AppCaptureEnabled: {}", e))?;
    actions.push("Đã tắt Windows GameDVR & ghi hình nền (giảm drop 1% Low).".to_string());

    // 4. DirectX High Performance GPU Preference + Fullscreen Optimization / High DPI Override
    if let Some(ref exe) = val_exe {
        let (gpu_key, _) = hkcu
            .create_subkey(r"Software\Microsoft\DirectX\UserGpuPreferences")
            .map_err(|e| format!("Không thể mở UserGpuPreferences: {}", e))?;
        let exe_str = exe.to_string_lossy().to_string();
        gpu_key
            .set_value(&exe_str, &"GpuPreference=2;")
            .map_err(|e| format!("Lỗi gán High Performance GPU: {}", e))?;
        actions.push("Đã gán High Performance GPU cho VALORANT-Win64-Shipping.exe.".to_string());

        let (layers_key, _) = hkcu
            .create_subkey(r"Software\Microsoft\Windows NT\CurrentVersion\AppCompatFlags\Layers")
            .map_err(|e| format!("Không thể mở AppCompatFlags\\Layers: {}", e))?;
        layers_key
            .set_value(&exe_str, &"~ DISABLEDXMAXIMIZEDWINDOWEDMODE HIGHDPIAWARE")
            .map_err(|e| format!("Lỗi đặt cờ Fullscreen/HighDPI: {}", e))?;
        actions.push("Đã tắt Fullscreen Optimization & bật High DPI Aware cho Valorant.".to_string());
    } else {
        notes.push("Không tìm thấy VALORANT-Win64-Shipping.exe tự động để gán GPU Preference & Fullscreen.".to_string());
    }

    Ok(ApplyReport {
        backup_manifest: manifest_path,
        actions_applied: actions,
        notes,
    })
}

/// Applies Administrator-level Windows scheduling & whitelisted service optimizations.
/// Requires elevated Administrator token; creates full manifest backup before writing.
pub fn apply_admin_optimizations(
    include_services: bool,
    activate_best_power_plan: bool,
    backup_root: &Path,
) -> Result<ApplyReport, String> {
    if !is_administrator() {
        return Err(
            "Tác vụ này cần quyền Administrator. Hãy bấm nút 'Mở quyền Admin (UAC)' ở góc trên rồi thử lại."
                .to_string(),
        );
    }

    let sys_prof = r"HKLM:\SOFTWARE\Microsoft\Windows NT\CurrentVersion\Multimedia\SystemProfile";
    let games_task =
        r"HKLM:\SOFTWARE\Microsoft\Windows NT\CurrentVersion\Multimedia\SystemProfile\Tasks\Games";
    let ifeo_perf = r"HKLM:\SOFTWARE\Microsoft\Windows NT\CurrentVersion\Image File Execution Options\VALORANT-Win64-Shipping.exe\PerfOptions";
    let power_throttle = r"HKLM:\SYSTEM\CurrentControlSet\Control\Power\PowerThrottling";

    let reg_snaps = vec![
        snapshot_registry_value(sys_prof, "SystemResponsiveness"),
        snapshot_registry_value(sys_prof, "NetworkThrottlingIndex"),
        snapshot_registry_value(games_task, "GPU Priority"),
        snapshot_registry_value(games_task, "Priority"),
        snapshot_registry_value(games_task, "Scheduling Category"),
        snapshot_registry_value(games_task, "SFIO Priority"),
        snapshot_registry_value(ifeo_perf, "CpuPriorityClass"),
        snapshot_registry_value(power_throttle, "PowerThrottlingOff"),
    ];

    let mut svc_snaps = Vec::new();
    let target_services = ["SysMain", "WSearch"];
    if include_services {
        for svc in target_services {
            validate_service_name(svc)?;
            if let Some(snap) = query_service_snapshot(svc) {
                svc_snaps.push(snap);
            }
        }
    }

    let stamp = Local::now().format("%Y%m%d-%H%M%S");
    let backup_dir = backup_root.join(format!("admin-{stamp}"));
    let manifest_path =
        create_backup_manifest(&[], &backup_dir, "admin", reg_snaps, svc_snaps)?;

    let mut actions = Vec::new();
    let mut notes = Vec::new();

    // 1. MMCSS Gaming Scheduler
    let hklm = RegKey::predef(HKEY_LOCAL_MACHINE);
    let (sp_key, _) = hklm
        .create_subkey(r"SOFTWARE\Microsoft\Windows NT\CurrentVersion\Multimedia\SystemProfile")
        .map_err(|e| format!("Không thể mở khóa MMCSS SystemProfile: {}", e))?;
    sp_key
        .set_value("SystemResponsiveness", &10u32)
        .map_err(|e| format!("Lỗi đặt SystemResponsiveness: {}", e))?;
    sp_key
        .set_value("NetworkThrottlingIndex", &0xFFFF_FFFFu32)
        .map_err(|e| format!("Lỗi đặt NetworkThrottlingIndex: {}", e))?;

    let (gt_key, _) = hklm
        .create_subkey(
            r"SOFTWARE\Microsoft\Windows NT\CurrentVersion\Multimedia\SystemProfile\Tasks\Games",
        )
        .map_err(|e| format!("Không thể mở khóa MMCSS Tasks\\Games: {}", e))?;
    gt_key
        .set_value("GPU Priority", &8u32)
        .map_err(|e| format!("Lỗi đặt GPU Priority: {}", e))?;
    gt_key
        .set_value("Priority", &6u32)
        .map_err(|e| format!("Lỗi đặt Priority: {}", e))?;
    gt_key
        .set_value("Scheduling Category", &"High")
        .map_err(|e| format!("Lỗi đặt Scheduling Category: {}", e))?;
    gt_key
        .set_value("SFIO Priority", &"High")
        .map_err(|e| format!("Lỗi đặt SFIO Priority: {}", e))?;
    actions.push("Đã tối ưu MMCSS Gaming Scheduler (Priority=6, High, NetworkThrottling=Off).".to_string());

    // 2. IFEO CPU Priority High (3) for VALORANT-Win64-Shipping.exe (never touches Vanguard)
    let (ifeo_key, _) = hklm
        .create_subkey(r"SOFTWARE\Microsoft\Windows NT\CurrentVersion\Image File Execution Options\VALORANT-Win64-Shipping.exe\PerfOptions")
        .map_err(|e| format!("Không thể mở khóa IFEO PerfOptions: {}", e))?;
    ifeo_key
        .set_value("CpuPriorityClass", &3u32)
        .map_err(|e| format!("Lỗi đặt CpuPriorityClass: {}", e))?;
    actions.push("Đã đặt CPU Priority = High (3) cho VALORANT-Win64-Shipping.exe.".to_string());

    // 2b. Disable Windows CPU Power Throttling (keeps Intel 12th/13th/14th gen P-cores unrestricted)
    let (pt_key, _) = hklm
        .create_subkey(r"SYSTEM\CurrentControlSet\Control\Power\PowerThrottling")
        .map_err(|e| format!("Không thể mở khóa PowerThrottling: {}", e))?;
    pt_key
        .set_value("PowerThrottlingOff", &1u32)
        .map_err(|e| format!("Lỗi đặt PowerThrottlingOff: {}", e))?;
    actions.push("Đã tắt Windows CPU Power Throttling (PowerThrottlingOff=1).".to_string());

    // 3. Activate highest-performance Power Plan already installed (non-destructive)
    if activate_best_power_plan {
        match ensure_best_power_plan() {
            Ok(plan_name) => actions.push(format!("Power Plan đang dùng mức tối đa: {}.", plan_name)),
            Err(e) => notes.push(format!("Giữ nguyên Power Plan hiện tại ({}).", e)),
        }
    }

    // 4. Whitelisted Services (SysMain, WSearch -> Manual)
    if include_services {
        for svc in target_services {
            validate_service_name(svc)?;
            if let Err(e) = run_hidden_command("sc", &["config", svc, "start=", "demand"]) {
                notes.push(format!("Không thể đổi khởi động dịch vụ {}: {}", svc, e));
            } else {
                let _ = run_hidden_command("sc", &["stop", svc]);
                actions.push(format!("Đã chuyển dịch vụ {} sang Manual.", svc));
            }
        }
    }

    notes.push("Khởi động lại máy để tối ưu MMCSS & dịch vụ phát huy hiệu lực tối đa.".to_string());

    Ok(ApplyReport {
        backup_manifest: manifest_path,
        actions_applied: actions,
        notes,
    })
}

fn ensure_best_power_plan() -> Result<String, String> {
    let list_out = run_hidden_command("powercfg", &["/list"])?;
    let mut best_guid: Option<(u8, String, String)> = None;

    for line in list_out.lines() {
        if !line.contains("GUID:") {
            continue;
        }
        let lower = line.to_lowercase();
        let rank = if lower.contains("revision") || lower.contains("ultra performance") {
            4
        } else if lower.contains("ultimate performance") {
            3
        } else if lower.contains("high performance") {
            2
        } else {
            0
        };
        if rank == 0 {
            continue;
        }
        // Extract GUID token after "GUID:"
        if let Some(after) = line.split("GUID:").nth(1) {
            let guid = after.split_whitespace().next().unwrap_or("").trim();
            if guid.len() >= 32 {
                let name = line
                    .split('(')
                    .nth(1)
                    .and_then(|s| s.split(')').next())
                    .unwrap_or("High Performance")
                    .to_string();
                let is_better = best_guid.as_ref().map(|b| rank > b.0).unwrap_or(true);
                if is_better {
                    best_guid = Some((rank, guid.to_string(), name));
                }
            }
        }
    }

    if let Some((_, guid, name)) = best_guid {
        run_hidden_command("powercfg", &["/setactive", &guid])?;
        Ok(name)
    } else {
        Err("Không tìm thấy Power Plan hiệu năng cao".to_string())
    }
}

/// Restores files, Registry keys, and whitelisted services from a backup manifest.
pub fn restore_full_backup(manifest_path: &Path) -> Result<String, String> {
    if is_valorant_running() {
        return Err("VALORANT đang chạy! Hãy tắt game trước khi khôi phục sao lưu.".to_string());
    }

    let preview = load_manifest(manifest_path)?;
    if preview.scope == "admin" && !is_administrator() {
        return Err(
            "Bản sao lưu này thuộc cấp Admin (HKLM/Services). Hãy bấm 'Mở quyền Admin (UAC)' rồi khôi phục lại."
                .to_string(),
        );
    }

    let manifest = restore_files_from_manifest(manifest_path)?;
    for snap in &manifest.registry_snapshots {
        restore_registry_snapshot(snap)?;
    }
    for svc in &manifest.service_snapshots {
        validate_service_name(&svc.name)?;
        let sc_mode = match svc.start_type.as_str() {
            "Automatic" => "auto",
            "Disabled" => "disabled",
            _ => "demand",
        };
        let _ = run_hidden_command("sc", &["config", &svc.name, "start=", sc_mode]);
        if svc.status == "Running" {
            let _ = run_hidden_command("sc", &["start", &svc.name]);
        }
    }

    Ok(format!(
        "Đã khôi phục nguyên trạng {} file, {} khóa Registry và {} dịch vụ (Scope: {}).",
        manifest.files.len(),
        manifest.registry_snapshots.len(),
        manifest.service_snapshots.len(),
        manifest.scope
    ))
}

/// Scans non-protected background apps consuming the most RAM/CPU so the user can choose what to trim.
pub fn list_booster_candidates() -> Vec<BoosterProcessGroup> {
    let mut sys = System::new();
    sys.refresh_processes_specifics(
        ProcessesToUpdate::All,
        ProcessRefreshKind::new().with_memory().with_cpu(),
    );

    let mut grouped: HashMap<String, BoosterProcessGroup> = HashMap::new();
    for (pid, proc_info) in sys.processes() {
        let name = proc_info.name().to_string_lossy().to_string();
        if is_protected_process(&name) {
            continue;
        }
        let ram_mb = (proc_info.memory() as f64) / (1024.0 * 1024.0);
        if ram_mb < 15.0 {
            continue;
        }
        let key = name.to_lowercase();
        let entry = grouped.entry(key).or_insert_with(|| BoosterProcessGroup {
            process_name: name,
            instance_count: 0,
            total_ram_mb: 0.0,
            total_cpu_pct: 0.0,
            pids: Vec::new(),
        });
        entry.instance_count += 1;
        entry.total_ram_mb += ram_mb;
        entry.total_cpu_pct += proc_info.cpu_usage();
        entry.pids.push(pid.as_u32());
    }

    let mut list: Vec<BoosterProcessGroup> = grouped.into_values().collect();
    list.sort_by(|a, b| {
        b.total_ram_mb
            .partial_cmp(&a.total_ram_mb)
            .unwrap_or(std::cmp::Ordering::Equal)
    });
    list.truncate(15);
    list
}

/// Safely lowers CPU scheduling priority to BelowNormal for user-selected background apps.
/// Re-verifies every PID's live process name against `is_protected_process` to prevent PID-reuse races.
pub fn lower_process_group_priority(process_name: &str, pids: &[u32]) -> Result<usize, String> {
    validate_booster_target_process(process_name)?;
    let mut sys = System::new();
    sys.refresh_processes_specifics(ProcessesToUpdate::All, ProcessRefreshKind::new());

    let mut changed = 0usize;
    for &pid in pids {
        let Some(live_proc) = sys.process(sysinfo::Pid::from_u32(pid)) else {
            continue;
        };
        let live_name = live_proc.name().to_string_lossy();
        if is_protected_process(&live_name) {
            continue;
        }
        unsafe {
            let h = OpenProcess(PROCESS_SET_INFORMATION, 0, pid);
            if !h.is_null() {
                if SetPriorityClass(h, BELOW_NORMAL_PRIORITY_CLASS) != 0 {
                    changed += 1;
                }
                CloseHandle(h);
            }
        }
    }
    Ok(changed)
}

/// Cleanly closes user-selected non-protected background applications (after 2-step confirmation).
/// Re-verifies every PID's live process name against `is_protected_process` right before termination.
pub fn close_process_group_safely(process_name: &str, pids: &[u32]) -> Result<usize, String> {
    validate_booster_target_process(process_name)?;
    let mut sys = System::new();
    sys.refresh_processes_specifics(ProcessesToUpdate::All, ProcessRefreshKind::new());

    let mut closed = 0usize;
    for &pid in pids {
        let Some(live_proc) = sys.process(sysinfo::Pid::from_u32(pid)) else {
            continue;
        };
        let live_name = live_proc.name().to_string_lossy();
        if is_protected_process(&live_name) {
            continue;
        }
        unsafe {
            let h = OpenProcess(PROCESS_TERMINATE, 0, pid);
            if !h.is_null() {
                if TerminateProcess(h, 0) != 0 {
                    closed += 1;
                }
                CloseHandle(h);
            }
        }
    }
    Ok(closed)
}

fn dir_size_bytes(path: &Path) -> u64 {
    let mut total = 0u64;
    let Ok(entries) = fs::read_dir(path) else {
        return 0;
    };
    for entry in entries.flatten() {
        let p = entry.path();
        if let Ok(meta) = entry.metadata() {
            if meta.is_dir() {
                total = total.saturating_add(dir_size_bytes(&p));
            } else {
                total = total.saturating_add(meta.len());
            }
        }
    }
    total
}

/// Lists disposable user cache/log directories directly under `%LOCALAPPDATA%\VALORANT\Saved`
/// (webcache*, Logs, Crashes). Never includes Config.
pub fn discover_valorant_user_cache_dirs() -> Vec<(PathBuf, u64)> {
    let Some(local_app_data) = std::env::var_os("LOCALAPPDATA") else {
        return Vec::new();
    };
    let saved_root = PathBuf::from(local_app_data).join("VALORANT").join("Saved");
    let Ok(entries) = fs::read_dir(&saved_root) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for entry in entries.flatten() {
        let p = entry.path();
        if p.is_dir() && validate_cache_cleanup_path(&p).is_ok() {
            let bytes = dir_size_bytes(&p);
            out.push((p, bytes));
        }
    }
    out
}

/// Safely cleans disposable VALORANT user webcache/Logs/Crashes directories (never touches Config or game files).
pub fn clean_valorant_user_cache() -> Result<(usize, f64), String> {
    if is_valorant_running() {
        return Err("VALORANT đang chạy! Hãy tắt game trước khi dọn bộ nhớ đệm webcache/Logs.".to_string());
    }

    let targets = discover_valorant_user_cache_dirs();
    if targets.is_empty() {
        return Ok((0, 0.0));
    }

    let mut removed_dirs = 0usize;
    let mut freed_bytes = 0u64;
    for (dir, size) in targets {
        validate_cache_cleanup_path(&dir)?;
        if fs::remove_dir_all(&dir).is_ok() {
            removed_dirs += 1;
            freed_bytes = freed_bytes.saturating_add(size);
        }
    }

    Ok((removed_dirs, (freed_bytes as f64) / (1024.0 * 1024.0)))
}

/// Launches VALORANT through the official Riot Client command-line arguments
/// (identical to clicking the official VALORANT desktop shortcut — zero hooks/bypasses).
pub fn launch_valorant_via_riot_client() -> Result<(), String> {
    let installs_file = Path::new(r"C:\ProgramData\Riot Games\RiotClientInstalls.json");
    let mut rc_exe: Option<PathBuf> = None;

    if let Ok(raw) = fs::read_to_string(installs_file) {
        if let Ok(json) = serde_json::from_str::<Value>(&raw) {
            for key in ["rc_live", "rc_default"] {
                if let Some(s) = json.get(key).and_then(|v| v.as_str()) {
                    let candidate = PathBuf::from(s.replace('/', "\\"));
                    if candidate.exists() {
                        rc_exe = Some(candidate);
                        break;
                    }
                }
            }
        }
    }

    if rc_exe.is_none() {
        for drive in ['E', 'C', 'D', 'F'] {
            let c = PathBuf::from(format!(
                r"{drive}:\Riot Games\Riot Client\RiotClientServices.exe"
            ));
            if c.exists() {
                rc_exe = Some(c);
                break;
            }
        }
    }

    let exe = rc_exe.ok_or_else(|| {
        "Không tìm thấy RiotClientServices.exe. Hãy mở Riot Client thủ công.".to_string()
    })?;

    Command::new(&exe)
        .args(["--launch-product=valorant", "--launch-patchline=live"])
        .spawn()
        .map_err(|e| format!("Không thể khởi chạy Riot Client: {}", e))?;
    Ok(())
}
