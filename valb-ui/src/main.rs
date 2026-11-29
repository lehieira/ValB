#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use std::fs;
use std::path::PathBuf;
use valb_optimizer::core::backup::{default_backup_root, list_backups};
use valb_optimizer::core::telemetry::collect_hardware_snapshot;
use valb_optimizer::ui::ValbApp;

fn run_self_check(report_path: Option<PathBuf>) -> i32 {
    let hw = collect_hardware_snapshot();
    let backup_root = default_backup_root();
    let backups = list_backups(&backup_root).unwrap_or_default();
    let summary = serde_json::json!({
        "status": "ok",
        "version": "2.0-fluent",
        "cpu": hw.cpu_brand,
        "physical_cores": hw.physical_cores,
        "logical_cores": hw.logical_cores,
        "cpu_usage_pct": (hw.cpu_usage_pct * 10.0).round() / 10.0,
        "gpu": hw.gpu.as_ref().map(|g| g.name.clone()),
        "power_plan": hw.power_plan_name,
        "is_admin": hw.is_admin,
        "valorant_running": hw.valorant_running,
        "config_files_found": hw.config_paths.len(),
        "config_locked_readonly": hw.config_locked_readonly,
        "user_cache_mb": (hw.user_cache_mb * 10.0).round() / 10.0,
        "fullscreen_dpi_optimized": hw.status.fullscreen_dpi_optimized,
        "power_throttling_disabled": hw.status.power_throttling_disabled,
        "optimization_score": hw.score,
        "backups_found": backups.len(),
        "backup_root": backup_root.to_string_lossy(),
    });
    if let Some(path) = report_path {
        let _ = fs::write(
            path,
            serde_json::to_string_pretty(&summary).unwrap_or_default(),
        );
    }
    0
}

fn main() -> eframe::Result<()> {
    let args: Vec<String> = std::env::args().collect();
    if args.iter().any(|a| a == "--self-check") {
        let out_path = args
            .iter()
            .position(|a| a == "--self-check")
            .and_then(|i| args.get(i + 1))
            .map(PathBuf::from);
        std::process::exit(run_self_check(out_path));
    }

    let mut viewport = egui::ViewportBuilder::default()
        .with_title("VALB — Valorant Optimizer")
        .with_inner_size([1040.0, 690.0])
        .with_min_inner_size([860.0, 580.0]);

    if let Ok(icon) = eframe::icon_data::from_png_bytes(include_bytes!("../assets/icon.png")) {
        viewport = viewport.with_icon(std::sync::Arc::new(icon));
    }

    let options = eframe::NativeOptions {
        viewport,
        ..Default::default()
    };

    eframe::run_native(
        "VALB Valorant Optimizer",
        options,
        Box::new(|cc| Ok(Box::new(ValbApp::new(cc)))),
    )
}
