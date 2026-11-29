use std::fs;
use std::path::{Path, PathBuf};
use valb_optimizer::core::backup::{
    create_backup_manifest, load_manifest, restore_files_from_manifest,
};
use valb_optimizer::core::config::{
    optimize_game_user_settings_content, OptimizationProfile, ScalabilitySettings,
};
use valb_optimizer::core::safety::{
    is_protected_process, validate_booster_target_process, validate_cache_cleanup_path,
    validate_config_file_path, validate_service_name,
};
use valb_optimizer::core::telemetry::{compute_optimization_score, OptimizationStatus};
use valb_optimizer::ui::state::{
    ActiveTab, LoadState, PendingConfirmAction, ToastKind, UiController,
};

fn sample_valorant_ini() -> &'static str {
    concat!(
        "[/Script/ShooterGame.ShooterGameUserSettings]\r\n",
        "DefaultMonitorDeviceID=\"MONITOR\\\\AOC2411\\\\{4d36e96e-e325-11ce-bfc1-08002be10318}\\\\0003\"\r\n",
        "bUseVSync=False\r\n",
        "ResolutionSizeX=1440\r\n",
        "ResolutionSizeY=1080\r\n",
        "PreferredFullscreenMode=0\r\n",
        "\r\n",
        "[ScalabilityGroups]\r\n",
        "sg.ViewDistanceQuality=3\r\n",
        "sg.AntiAliasingQuality=3\r\n",
        "sg.ShadowQuality=3\r\n",
        "sg.GlobalIlluminationQuality=3\r\n",
        "sg.ReflectionQuality=3\r\n",
        "sg.PostProcessQuality=3\r\n",
        "sg.TextureQuality=0\r\n",
        "sg.EffectsQuality=3\r\n",
        "sg.FoliageQuality=3\r\n",
        "sg.ShadingQuality=3\r\n",
        "\r\n",
        "[/Script/Engine.GameUserSettings]\r\n",
        "bUseDesiredScreenHeight=False\r\n"
    )
}

#[test]
fn ac01_competitive_balanced_and_ultra_profiles_preserve_user_settings_and_are_idempotent() {
    let balanced = ScalabilitySettings::from_profile(OptimizationProfile::CompetitiveBalanced);
    assert_eq!(balanced.view_distance, 1);
    assert_eq!(balanced.shadow, 0);
    assert_eq!(balanced.global_illumination, 0);

    let out1 = optimize_game_user_settings_content(sample_valorant_ini(), &balanced)
        .expect("Balanced profile should succeed");
    let out2 = optimize_game_user_settings_content(&out1, &balanced)
        .expect("Second run should succeed");
    assert_eq!(out1, out2, "INI optimization must be strictly idempotent");
    assert!(out1.contains("ResolutionSizeX=1440"));
    assert!(out1.contains("ResolutionSizeY=1080"));
    assert!(out1.contains("PreferredFullscreenMode=0"));
    assert!(out1.contains("sg.ViewDistanceQuality=1"));
    assert!(out1.contains("sg.ShadowQuality=0"));
    assert!(out1.contains("sg.GlobalIlluminationQuality=0"));
    assert!(out1.contains("sg.ShadingQuality=0"));

    // UltraMaxFps sets all 10 groups to 0, even when [ScalabilityGroups] is initially missing
    let minimal_ini = "[/Script/ShooterGame.ShooterGameUserSettings]\r\nResolutionSizeX=1440\r\n";
    let ultra = ScalabilitySettings::from_profile(OptimizationProfile::UltraMaxFps);
    assert_eq!(ultra.view_distance, 0);
    let ultra_out = optimize_game_user_settings_content(minimal_ini, &ultra)
        .expect("Ultra profile should append missing [ScalabilityGroups]");
    assert_eq!(ultra_out.matches("[ScalabilityGroups]").count(), 1);
    assert!(ultra_out.contains("sg.ViewDistanceQuality=0"));
    assert!(ultra_out.contains("sg.EffectsQuality=0"));

    // Reject empty INI cleanly without panic
    assert!(optimize_game_user_settings_content("   ", &balanced).is_err());
}

#[test]
fn ac02_vanguard_antiban_guard_blocks_protected_files_services_and_processes() {
    // Config file whitelist
    assert!(validate_config_file_path(Path::new(
        r"C:\Users\TestUser\AppData\Local\VALORANT\Saved\Config\abc-ap\WindowsClient\GameUserSettings.ini"
    ))
    .is_ok());
    assert!(validate_config_file_path(Path::new(
        r"C:\Users\TestUser\AppData\Local\VALORANT\Saved\Config\abc-ap\Windows\RiotUserSettings.ini"
    ))
    .is_err());
    assert!(validate_config_file_path(Path::new(
        r"E:\Riot Games\VALORANT\live\ShooterGame\Content\Paks\pakchunk0.pak"
    ))
    .is_err());
    assert!(validate_config_file_path(Path::new(
        r"E:\Riot Games\VALORANT\live\ShooterGame\Binaries\Win64\GameUserSettings.ini"
    ))
    .is_err());

    // Service whitelist
    assert!(validate_service_name("SysMain").is_ok());
    assert!(validate_service_name("WSearch").is_ok());
    assert!(validate_service_name("vgc").is_err());
    assert!(validate_service_name("vgk").is_err());
    assert!(validate_service_name("WinDefend").is_err());
    assert!(validate_service_name("NVDisplay.ContainerLocalSystem").is_err());

    // Protected process guard (must NEVER close/deprioritize Riot Vanguard, Valorant, or Windows core)
    for forbidden in [
        "VALORANT-Win64-Shipping.exe",
        "vgc.exe",
        "vgtray.exe",
        "RiotClientServices.exe",
        "explorer.exe",
        "dwm.exe",
        "csrss.exe",
        "lsass.exe",
        "audiodg.exe",
        "valb-optimizer.exe",
    ] {
        assert!(
            is_protected_process(forbidden),
            "{forbidden} must be protected"
        );
        assert!(
            validate_booster_target_process(forbidden).is_err(),
            "{forbidden} must be rejected by booster guard"
        );
    }

    // Normal user background apps are allowed when user explicitly selects them
    assert!(validate_booster_target_process("chrome.exe").is_ok());
    assert!(validate_booster_target_process("vesktop.exe").is_ok());
}

#[test]
fn ac03_backup_and_restore_preserves_bytes_readonly_and_reads_powershell_manifest() {
    let temp_root = std::env::temp_dir().join(format!(
        "valb_rust_test_{}",
        chrono::Utc::now().timestamp_nanos_opt().unwrap_or(1)
    ));
    let cfg_dir = temp_root.join("AppData\\Local\\VALORANT\\Saved\\Config\\WindowsClient");
    let backup_dir = temp_root.join("backups\\user-test");
    fs::create_dir_all(&cfg_dir).unwrap();

    let ini_path = cfg_dir.join("GameUserSettings.ini");
    let original = sample_valorant_ini();
    fs::write(&ini_path, original).unwrap();

    let manifest_path = create_backup_manifest(
        &[ini_path.clone()],
        &backup_dir,
        "user",
        vec![],
        vec![],
    )
    .expect("Backup manifest should be created");
    assert!(manifest_path.exists());

    // Modify file and lock Read-Only
    let optimized = optimize_game_user_settings_content(
        original,
        &ScalabilitySettings::from_profile(OptimizationProfile::UltraMaxFps),
    )
    .unwrap();
    fs::write(&ini_path, &optimized).unwrap();
    let mut perms = fs::metadata(&ini_path).unwrap().permissions();
    perms.set_readonly(true);
    fs::set_permissions(&ini_path, perms).unwrap();

    // Restore
    let manifest = restore_files_from_manifest(&manifest_path).expect("Restore should succeed");
    assert_eq!(manifest.scope, "user");
    let restored = fs::read_to_string(&ini_path).unwrap();
    assert_eq!(restored, original, "Restored content must match byte-for-byte");
    assert!(
        !fs::metadata(&ini_path).unwrap().permissions().readonly(),
        "Read-only flag must revert to original false"
    );

    // Also verify compatibility with existing PowerShell backup manifest schema if present in D:\VALB\backups
    let ps_manifest_sample = r#"{
        "SchemaVersion": 1,
        "Scope": "user",
        "CreatedAtUtc": "2026-11-29T09:04:03.0000000Z",
        "Files": [
            {
                "OriginalPath": "C:\\Users\\Test\\AppData\\Local\\VALORANT\\Saved\\Config\\WindowsClient\\GameUserSettings.ini",
                "BackupFile": "file_1_GameUserSettings.ini",
                "WasReadOnly": false
            }
        ],
        "RegistrySnapshots": [],
        "ServiceSnapshots": []
    }"#;
    let ps_manifest_path = temp_root.join("ps_manifest.json");
    fs::write(&ps_manifest_path, ps_manifest_sample).unwrap();
    let parsed = load_manifest(&ps_manifest_path).expect("Must parse PowerShell manifest.json schema");
    assert_eq!(parsed.schema_version, 1);
    assert_eq!(parsed.files.len(), 1);

    let _ = fs::remove_dir_all(&temp_root);
}

#[test]
fn ac04_optimization_score_accurately_reflects_system_state() {
    let empty = OptimizationStatus::default();
    assert_eq!(compute_optimization_score(&empty), 0);

    let full = OptimizationStatus {
        scalability_optimized: true,
        game_mode_enabled: true,
        gpu_high_perf_set: true,
        game_dvr_disabled: true,
        fullscreen_dpi_optimized: true,
        mmcss_optimized: true,
        ifeo_high_priority_set: true,
        power_throttling_disabled: true,
        power_plan_high_perf: true,
        background_services_manual: true,
    };
    assert_eq!(compute_optimization_score(&full), 100);

    let partial = OptimizationStatus {
        scalability_optimized: true,
        game_mode_enabled: true,
        gpu_high_perf_set: true,
        game_dvr_disabled: true,
        ..OptimizationStatus::default()
    };
    let score = compute_optimization_score(&partial);
    assert!(score > 0 && score < 100, "Partial score should be between 1 and 99, got {score}");
}

#[test]
fn ac07_cache_cleanup_guard_allows_only_valorant_user_webcache_logs_crashes() {
    assert!(validate_cache_cleanup_path(Path::new(
        r"C:\Users\TestUser\AppData\Local\VALORANT\Saved\webcache_4430"
    ))
    .is_ok());
    assert!(validate_cache_cleanup_path(Path::new(
        r"C:\Users\TestUser\AppData\Local\VALORANT\Saved\Logs"
    ))
    .is_ok());
    assert!(validate_cache_cleanup_path(Path::new(
        r"C:\Users\TestUser\AppData\Local\VALORANT\Saved\Crashes"
    ))
    .is_ok());

    // Must STRICTLY block Config, game install dir, and unrelated folders
    assert!(validate_cache_cleanup_path(Path::new(
        r"C:\Users\TestUser\AppData\Local\VALORANT\Saved\Config"
    ))
    .is_err());
    assert!(validate_cache_cleanup_path(Path::new(
        r"C:\Users\TestUser\AppData\Local\VALORANT\Saved\Config\WindowsClient\GameUserSettings.ini"
    ))
    .is_err());
    assert!(validate_cache_cleanup_path(Path::new(
        r"E:\Riot Games\VALORANT\live\ShooterGame\Saved\Logs"
    ))
    .is_err());
    assert!(validate_cache_cleanup_path(Path::new(r"C:\Windows\System32")).is_err());
}

#[test]
fn ac09_fluent_v2_navigation_and_typed_close_apps_modal() {
    let mut ui = UiController::default();
    assert_eq!(ui.active_tab, ActiveTab::Home);
    ui.active_tab = ActiveTab::Optimize;
    ui.active_tab = ActiveTab::PreMatch;
    ui.active_tab = ActiveTab::BackupsAndGuide;

    ui.open_confirm(PendingConfirmAction::CloseBackgroundApps {
        items: vec![
            ("chrome.exe".to_string(), vec![1001, 1002]),
            ("vesktop.exe".to_string(), vec![2001]),
        ],
    });
    assert!(matches!(
        ui.confirm_modal,
        Some(PendingConfirmAction::CloseBackgroundApps { ref items }) if items.len() == 2
    ));
}

#[test]
fn app_icon_png_decodes_cleanly_as_256x256_rgba() {
    let icon = eframe::icon_data::from_png_bytes(include_bytes!("../assets/icon.png"))
        .expect("Embedded app icon PNG must decode cleanly");
    assert_eq!(icon.width, 256);
    assert_eq!(icon.height, 256);
    assert_eq!(icon.rgba.len(), 256 * 256 * 4);
}

#[test]
fn ac05_ui_state_machine_enforces_4_states_anti_double_submit_toast_and_confirm_modal() {
    let mut ui = UiController::default();

    // Anti double-submit
    assert!(ui.try_begin_action("Đang tối ưu..."));
    assert!(ui.is_busy);
    assert!(!ui.try_begin_action("Bấm trùng lần 2"), "Second submit while busy MUST be blocked");
    ui.end_action();
    assert!(!ui.is_busy);

    // Toast auto-dismiss
    ui.show_toast(ToastKind::Success, "Thành công", "Đã áp dụng", 1000);
    assert!(ui.toast.is_some());
    ui.dismiss_expired_toast(2000);
    assert!(ui.toast.is_some());
    ui.dismiss_expired_toast(10_000);
    assert!(ui.toast.is_none(), "Expired toast must auto-dismiss");

    // 2-step confirmation modal
    ui.open_confirm(PendingConfirmAction::RestoreBackup {
        manifest_path: "D:\\VALB\\backups\\user-1\\manifest.json".to_string(),
        label: "user-1".to_string(),
    });
    assert!(ui.confirm_modal.is_some());
    ui.close_confirm();
    assert!(ui.confirm_modal.is_none());

    // 4 UI States representation check
    let loading: LoadState<Vec<PathBuf>> = LoadState::Loading;
    let empty: LoadState<Vec<PathBuf>> = LoadState::Empty("Chưa có bản sao lưu".to_string());
    let err: LoadState<Vec<PathBuf>> = LoadState::Error("Không thể đọc dữ liệu".to_string());
    let ready: LoadState<Vec<PathBuf>> = LoadState::Ready(vec![PathBuf::from("manifest.json")]);
    assert!(matches!(loading, LoadState::Loading));
    assert!(matches!(empty, LoadState::Empty(_)));
    assert!(matches!(err, LoadState::Error(_)));
    assert!(matches!(ready, LoadState::Ready(ref v) if v.len() == 1));
}
