use crate::core::config::{
    discover_valorant_config_paths, is_any_config_read_only, parse_scalability_from_content,
    resolve_valorant_exe_path, ScalabilitySettings,
};
use crate::core::safety::is_valorant_running;
use crate::core::system::{
    discover_valorant_user_cache_dirs, is_administrator, query_service_snapshot, read_reg_dword,
    read_reg_string, run_hidden_command,
};
use std::fs;
use std::path::PathBuf;
use sysinfo::{CpuRefreshKind, MemoryRefreshKind, RefreshKind, System, MINIMUM_CPU_UPDATE_INTERVAL};

#[derive(Debug, Clone, Default)]
pub struct OptimizationStatus {
    pub scalability_optimized: bool,
    pub game_mode_enabled: bool,
    pub gpu_high_perf_set: bool,
    pub game_dvr_disabled: bool,
    pub fullscreen_dpi_optimized: bool,
    pub mmcss_optimized: bool,
    pub ifeo_high_priority_set: bool,
    pub power_throttling_disabled: bool,
    pub power_plan_high_perf: bool,
    pub background_services_manual: bool,
}

#[derive(Debug, Clone)]
pub struct GpuTelemetry {
    pub name: String,
    pub driver_version: String,
    pub temp_c: String,
    pub power_draw: String,
    pub graphics_clock: String,
    pub pcie_link: String,
}

#[derive(Debug, Clone)]
pub struct HardwareSnapshot {
    pub cpu_brand: String,
    pub physical_cores: usize,
    pub logical_cores: usize,
    pub cpu_usage_pct: f32,
    pub cpu_base_mhz: u64,
    pub ram_used_gb: f64,
    pub ram_total_gb: f64,
    pub gpu: Option<GpuTelemetry>,
    pub power_plan_name: String,
    pub vanguard_service_status: String,
    pub valorant_running: bool,
    pub is_admin: bool,
    pub config_paths: Vec<PathBuf>,
    pub current_scalability: Option<ScalabilitySettings>,
    pub config_locked_readonly: bool,
    pub user_cache_mb: f64,
    pub user_cache_dirs: usize,
    pub status: OptimizationStatus,
    pub score: u8,
}

/// Computes weighted 0..=100 optimization score across all 10 verified FPS categories.
pub fn compute_optimization_score(status: &OptimizationStatus) -> u8 {
    let mut score: u8 = 0;
    if status.scalability_optimized {
        score += 20;
    }
    if status.game_mode_enabled {
        score += 8;
    }
    if status.gpu_high_perf_set {
        score += 8;
    }
    if status.game_dvr_disabled {
        score += 8;
    }
    if status.fullscreen_dpi_optimized {
        score += 8;
    }
    if status.mmcss_optimized {
        score += 12;
    }
    if status.ifeo_high_priority_set {
        score += 10;
    }
    if status.power_throttling_disabled {
        score += 10;
    }
    if status.power_plan_high_perf {
        score += 8;
    }
    if status.background_services_manual {
        score += 8;
    }
    score
}

fn query_nvidia_smi() -> Option<GpuTelemetry> {
    let out = run_hidden_command(
        "nvidia-smi",
        &[
            "--query-gpu=name,driver_version,temperature.gpu,power.draw,clocks.current.graphics,pcie.link.gen.current,pcie.link.width.current",
            "--format=csv,noheader,nounits",
        ],
    )
    .ok()?;
    let line = out.lines().next()?.trim();
    let cols: Vec<&str> = line.split(',').map(|s| s.trim()).collect();
    if cols.len() < 7 {
        return None;
    }
    Some(GpuTelemetry {
        name: cols[0].to_string(),
        driver_version: cols[1].to_string(),
        temp_c: format!("{}°C", cols[2]),
        power_draw: format!("{} W", cols[3]),
        graphics_clock: format!("{} MHz", cols[4]),
        pcie_link: format!("PCIe Gen {} x{}", cols[5], cols[6]),
    })
}

fn query_active_power_plan_name() -> String {
    let Ok(out) = run_hidden_command("powercfg", &["/getactivescheme"]) else {
        return "Không xác định".to_string();
    };
    out.split('(')
        .nth(1)
        .and_then(|s| s.split(')').next())
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "Mặc định".to_string())
}

/// 100% Read-Only hardware & 10-category optimization audit (runs off UI thread).
pub fn collect_hardware_snapshot() -> HardwareSnapshot {
    let mut sys = System::new_with_specifics(
        RefreshKind::new()
            .with_cpu(CpuRefreshKind::everything())
            .with_memory(MemoryRefreshKind::everything()),
    );
    // Double-sample CPU over MINIMUM_CPU_UPDATE_INTERVAL so global_cpu_usage() is live & accurate
    std::thread::sleep(MINIMUM_CPU_UPDATE_INTERVAL);
    sys.refresh_cpu_usage();

    let cpu_brand = sys
        .cpus()
        .first()
        .map(|c| c.brand().trim().to_string())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "—".to_string());
    let physical_cores = sys.physical_core_count().unwrap_or(0);
    let logical_cores = sys.cpus().len();
    let cpu_base_mhz = sys.cpus().first().map(|c| c.frequency()).unwrap_or(0);
    let cpu_usage_pct = sys.global_cpu_usage();

    let ram_total_gb = (sys.total_memory() as f64) / (1024.0 * 1024.0 * 1024.0);
    let ram_used_gb = (sys.used_memory() as f64) / (1024.0 * 1024.0 * 1024.0);

    let gpu = query_nvidia_smi();
    let power_plan_name = query_active_power_plan_name();
    let power_lower = power_plan_name.to_lowercase();
    let power_plan_high_perf = power_lower.contains("ultra")
        || power_lower.contains("ultimate")
        || power_lower.contains("high performance")
        || power_lower.contains("revision");

    let vanguard_service_status = query_service_snapshot("vgc")
        .map(|s| format!("{} ({})", s.status, s.start_type))
        .unwrap_or_else(|| "Chưa phát hiện".to_string());

    let config_paths = discover_valorant_config_paths();
    let config_locked_readonly = is_any_config_read_only(&config_paths);
    let current_scalability = config_paths
        .first()
        .and_then(|p| fs::read_to_string(p).ok())
        .and_then(|c| parse_scalability_from_content(&c));

    let scalability_optimized = current_scalability
        .as_ref()
        .map(|s| s.is_optimized_for_fps())
        .unwrap_or(false);

    let game_mode_enabled = read_reg_dword(r"HKCU:\Software\Microsoft\GameBar", "AutoGameModeEnabled")
        .map(|v| v == 1)
        .unwrap_or(false);

    let game_dvr_disabled = read_reg_dword(r"HKCU:\System\GameConfigStore", "GameDVR_Enabled")
        .map(|v| v == 0)
        .unwrap_or(false);

    let val_exe = resolve_valorant_exe_path();
    let gpu_high_perf_set = val_exe
        .as_ref()
        .and_then(|exe| {
            read_reg_string(
                r"HKCU:\Software\Microsoft\DirectX\UserGpuPreferences",
                &exe.to_string_lossy(),
            )
        })
        .map(|v| v.contains("GpuPreference=2"))
        .unwrap_or(false);

    let fullscreen_dpi_optimized = val_exe
        .as_ref()
        .and_then(|exe| {
            read_reg_string(
                r"HKCU:\Software\Microsoft\Windows NT\CurrentVersion\AppCompatFlags\Layers",
                &exe.to_string_lossy(),
            )
        })
        .map(|v| {
            let up = v.to_uppercase();
            up.contains("DISABLEDXMAXIMIZEDWINDOWEDMODE") && up.contains("HIGHDPIAWARE")
        })
        .unwrap_or(false);

    let sys_resp = read_reg_dword(
        r"HKLM:\SOFTWARE\Microsoft\Windows NT\CurrentVersion\Multimedia\SystemProfile",
        "SystemResponsiveness",
    );
    let games_prio = read_reg_dword(
        r"HKLM:\SOFTWARE\Microsoft\Windows NT\CurrentVersion\Multimedia\SystemProfile\Tasks\Games",
        "Priority",
    );
    let games_sched = read_reg_string(
        r"HKLM:\SOFTWARE\Microsoft\Windows NT\CurrentVersion\Multimedia\SystemProfile\Tasks\Games",
        "Scheduling Category",
    );
    let mmcss_optimized = sys_resp.map(|v| v <= 10).unwrap_or(false)
        && games_prio.map(|v| v >= 6).unwrap_or(false)
        && games_sched
            .as_deref()
            .map(|s| s.eq_ignore_ascii_case("High"))
            .unwrap_or(false);

    let ifeo_high_priority_set = read_reg_dword(
        r"HKLM:\SOFTWARE\Microsoft\Windows NT\CurrentVersion\Image File Execution Options\VALORANT-Win64-Shipping.exe\PerfOptions",
        "CpuPriorityClass",
    )
    .map(|v| v == 3)
    .unwrap_or(false);

    let power_throttling_disabled = read_reg_dword(
        r"HKLM:\SYSTEM\CurrentControlSet\Control\Power\PowerThrottling",
        "PowerThrottlingOff",
    )
    .map(|v| v == 1)
    .unwrap_or(false);

    let sysmain_manual = query_service_snapshot("SysMain")
        .map(|s| s.start_type != "Automatic")
        .unwrap_or(false);
    let wsearch_manual = query_service_snapshot("WSearch")
        .map(|s| s.start_type != "Automatic")
        .unwrap_or(false);
    let background_services_manual = sysmain_manual && wsearch_manual;

    let cache_dirs = discover_valorant_user_cache_dirs();
    let user_cache_dirs = cache_dirs.len();
    let user_cache_mb =
        (cache_dirs.iter().map(|(_, b)| *b).sum::<u64>() as f64) / (1024.0 * 1024.0);

    let status = OptimizationStatus {
        scalability_optimized,
        game_mode_enabled,
        gpu_high_perf_set,
        game_dvr_disabled,
        fullscreen_dpi_optimized,
        mmcss_optimized,
        ifeo_high_priority_set,
        power_throttling_disabled,
        power_plan_high_perf,
        background_services_manual,
    };
    let score = compute_optimization_score(&status);

    HardwareSnapshot {
        cpu_brand,
        physical_cores,
        logical_cores,
        cpu_usage_pct,
        cpu_base_mhz,
        ram_used_gb,
        ram_total_gb,
        gpu,
        power_plan_name,
        vanguard_service_status,
        valorant_running: is_valorant_running(),
        is_admin: is_administrator(),
        config_paths,
        current_scalability,
        config_locked_readonly,
        user_cache_mb,
        user_cache_dirs,
        status,
        score,
    }
}
