use crate::core::backup::BackupSummary;
use crate::core::config::{OptimizationProfile, ScalabilitySettings};
use crate::core::system::BoosterProcessGroup;
use crate::core::telemetry::HardwareSnapshot;
use crate::ui::state::{ActiveTab, LoadState, PendingConfirmAction, ToastKind, ToastMessage};
use crate::ui::theme::{
    empty_state_panel, error_state_panel, fluent_card, fluent_danger_button, fluent_expander,
    fluent_pill, fluent_primary_button, fluent_score_ring, fluent_secondary_button,
    fluent_segmented, fluent_settings_row, fluent_status_dot, fluent_toggle, skeleton_card, ACCENT,
    BG_CARD, BORDER_SUBTLE, DANGER_BG, DANGER_BORDER, DANGER_DOT, FONT_BODY, FONT_CAPTION,
    FONT_SECTION, FONT_SUBTITLE, FONT_TITLE, INFO_BG, INFO_BORDER, SPACE_BASE, SPACE_LG, SPACE_MD,
    SPACE_SM, SPACE_XS, SUCCESS_BG, SUCCESS_BORDER, SUCCESS_DOT, TEXT_PRIMARY, TEXT_SECONDARY,
    TEXT_TERTIARY, WARNING_BG, WARNING_BORDER, WARNING_DOT,
};
use egui::{Align, Frame, Margin, ProgressBar, RichText, Rounding, Stroke, Ui};
use std::collections::HashSet;

#[derive(Debug, Clone)]
pub enum ViewAction {
    RefreshAll,
    RefreshBooster,
    SwitchTab(ActiveTab),
    ApplyUserOptimizations,
    ApplyAdminOptimizations,
    CleanValorantCache,
    RelaunchAdmin,
    RequestConfirm(PendingConfirmAction),
    LowerPrioritySelected { items: Vec<(String, Vec<u32>)> },
    BoostAndLaunchValorant { items: Vec<(String, Vec<u32>)> },
    CloseAppForMatch,
}

pub struct OptimizerFormState {
    pub profile: OptimizationProfile,
    pub custom: ScalabilitySettings,
    pub lock_read_only: bool,
    pub admin_include_services: bool,
    pub admin_best_power_plan: bool,
}

impl Default for OptimizerFormState {
    fn default() -> Self {
        Self {
            profile: OptimizationProfile::CompetitiveBalanced,
            custom: ScalabilitySettings::from_profile(OptimizationProfile::CompetitiveBalanced),
            lock_read_only: false,
            admin_include_services: true,
            admin_best_power_plan: true,
        }
    }
}

impl OptimizerFormState {
    pub fn effective_settings(&self) -> ScalabilitySettings {
        match self.profile {
            OptimizationProfile::Custom => self.custom.clone(),
            other => ScalabilitySettings::from_profile(other),
        }
    }
}

pub struct ChecklistState {
    pub items: [bool; 8],
}

impl Default for ChecklistState {
    fn default() -> Self {
        Self { items: [false; 8] }
    }
}

// ============================================================================
// Page 1: Trang chủ (Clean Windows 11 Home — Zero Visual Clutter)
// ============================================================================
pub fn render_home(
    ui: &mut Ui,
    hw_state: &LoadState<HardwareSnapshot>,
    is_busy: bool,
    busy_label: Option<&str>,
) -> Option<ViewAction> {
    let mut action = None;

    ui.horizontal(|ui| {
        ui.label(RichText::new("Trang chủ").size(FONT_TITLE).strong().color(TEXT_PRIMARY));
        ui.with_layout(egui::Layout::right_to_left(Align::Center), |ui| {
            if fluent_secondary_button(ui, "Làm mới", !is_busy).clicked() {
                action = Some(ViewAction::RefreshAll);
            }
            ui.add_space(SPACE_SM);
            fluent_pill(ui, "Vanguard Safe 100%", SUCCESS_DOT);
        });
    });
    ui.add_space(SPACE_BASE);

    match hw_state {
        LoadState::Loading => {
            skeleton_card(ui, 118.0, "Đang quét cấu hình phần cứng & 10 hạng mục tối ưu...");
            ui.add_space(SPACE_MD);
            skeleton_card(ui, 108.0, "Đang kiểm tra CPU, GPU NVIDIA & GameUserSettings.ini...");
        }
        LoadState::Empty(msg) => {
            if empty_state_panel(ui, "Chưa có dữ liệu phần cứng", msg, "Quét ngay") {
                action = Some(ViewAction::RefreshAll);
            }
        }
        LoadState::Error(err) => {
            if error_state_panel(ui, "Không thể đọc trạng thái máy", err, "Thử lại") {
                action = Some(ViewAction::RefreshAll);
            }
        }
        LoadState::Ready(hw) => {
            if hw.valorant_running {
                Frame::none()
                    .fill(WARNING_BG)
                    .stroke(Stroke::new(1.0_f32, WARNING_BORDER))
                    .rounding(Rounding::same(6.0))
                    .inner_margin(Margin::symmetric(SPACE_BASE, SPACE_MD))
                    .show(ui, |ui| {
                        ui.label(
                            RichText::new("VALORANT đang chạy — Chế độ an toàn đang khóa chỉnh sửa config. Hãy tắt game trước khi áp dụng hoặc khôi phục.")
                                .size(FONT_BODY)
                                .color(WARNING_DOT),
                        );
                    });
                ui.add_space(SPACE_MD);
            }

            // Hero Readiness Card
            let user_all_done = hw.status.scalability_optimized
                && hw.status.game_mode_enabled
                && hw.status.gpu_high_perf_set
                && hw.status.game_dvr_disabled
                && hw.status.fullscreen_dpi_optimized;
            let admin_all_done = hw.status.mmcss_optimized
                && hw.status.ifeo_high_priority_set
                && hw.status.power_throttling_disabled
                && hw.status.power_plan_high_perf
                && hw.status.background_services_manual;

            fluent_card(ui, |ui| {
                ui.horizontal(|ui| {
                    fluent_score_ring(ui, hw.score);
                    ui.add_space(SPACE_BASE);

                    ui.vertical(|ui| {
                        let headline = if hw.score == 100 {
                            "Hệ thống đã tối ưu 100% cho Max FPS"
                        } else if !user_all_done {
                            "Còn mục tối ưu cấp User chưa bật"
                        } else {
                            "Còn mục tối ưu cấp Hệ thống (Admin)"
                        };
                        ui.label(RichText::new(headline).size(FONT_SUBTITLE).strong().color(TEXT_PRIMARY));
                        ui.add_space(SPACE_XS);
                        let sub = if hw.score == 100 {
                            "Mọi thiết lập Windows, UE5 & độ trễ đã đạt tối đa. Không hook game, không chạm Vanguard."
                        } else if !user_all_done {
                            "Tối ưu GameUserSettings.ini, Game Mode, GPU High Performance & Fullscreen/DPI trong 1 click."
                        } else if !hw.is_admin {
                            "Bấm mở quyền Admin (UAC) để bật PowerThrottlingOff, MMCSS & IFEO High Priority đạt 100/100."
                        } else {
                            "Bạn đã có quyền Admin — bấm áp dụng để hoàn tất 100/100 điểm tối ưu."
                        };
                        ui.label(RichText::new(sub).size(FONT_BODY).color(TEXT_SECONDARY));
                        ui.add_space(SPACE_MD);

                        ui.horizontal(|ui| {
                            if hw.score == 100 {
                                let label = if is_busy {
                                    busy_label.unwrap_or("Đang xử lý...")
                                } else {
                                    "Boost & Mở Valorant"
                                };
                                if fluent_primary_button(ui, label, !is_busy && !hw.valorant_running).clicked() {
                                    action = Some(ViewAction::BoostAndLaunchValorant { items: Vec::new() });
                                }
                                ui.add_space(SPACE_SM);
                                if fluent_secondary_button(ui, "Tùy chỉnh chi tiết", !is_busy).clicked() {
                                    action = Some(ViewAction::SwitchTab(ActiveTab::Optimize));
                                }
                            } else if !user_all_done {
                                let label = if is_busy {
                                    busy_label.unwrap_or("Đang áp dụng...")
                                } else {
                                    "Tối ưu Cấp User ngay"
                                };
                                if fluent_primary_button(ui, label, !is_busy && !hw.valorant_running).clicked() {
                                    action = Some(ViewAction::ApplyUserOptimizations);
                                }
                                ui.add_space(SPACE_SM);
                                if fluent_secondary_button(ui, "Xem tùy chọn", !is_busy).clicked() {
                                    action = Some(ViewAction::SwitchTab(ActiveTab::Optimize));
                                }
                            } else if !admin_all_done && !hw.is_admin {
                                if fluent_primary_button(ui, "Mở quyền Admin (UAC)", !is_busy).clicked() {
                                    action = Some(ViewAction::RelaunchAdmin);
                                }
                                ui.add_space(SPACE_SM);
                                if fluent_secondary_button(ui, "Mở trang Tối ưu", !is_busy).clicked() {
                                    action = Some(ViewAction::SwitchTab(ActiveTab::Optimize));
                                }
                            } else {
                                let label = if is_busy {
                                    busy_label.unwrap_or("Đang áp dụng...")
                                } else {
                                    "Hoàn tất 100% (Admin)"
                                };
                                if fluent_primary_button(ui, label, !is_busy).clicked() {
                                    action = Some(ViewAction::ApplyAdminOptimizations);
                                }
                            }
                        });
                    });
                });
            });

            ui.add_space(SPACE_MD);

            // Clean Single-Card 4-Column Hardware Strip
            fluent_card(ui, |ui| {
                ui.columns(4, |cols| {
                    cols[0].vertical(|ui| {
                        ui.label(RichText::new("CPU").size(FONT_CAPTION).color(TEXT_TERTIARY));
                        ui.add_space(SPACE_XS);
                        let short_cpu = hw
                            .cpu_brand
                            .replace("13th Gen Intel(R) Core(TM) ", "Intel ")
                            .replace("Intel(R) Core(TM) ", "Intel ");
                        ui.label(RichText::new(short_cpu).size(FONT_BODY).strong().color(TEXT_PRIMARY));
                        ui.label(
                            RichText::new(format!(
                                "{}P / {}T • Tải {:.0}%",
                                hw.physical_cores, hw.logical_cores, hw.cpu_usage_pct
                            ))
                            .size(FONT_CAPTION)
                            .color(TEXT_SECONDARY),
                        );
                    });

                    cols[1].vertical(|ui| {
                        ui.label(RichText::new("GPU").size(FONT_CAPTION).color(TEXT_TERTIARY));
                        ui.add_space(SPACE_XS);
                        if let Some(ref gpu) = hw.gpu {
                            let short_gpu = gpu.name.replace("NVIDIA GeForce ", "");
                            ui.label(RichText::new(short_gpu).size(FONT_BODY).strong().color(TEXT_PRIMARY));
                            ui.label(
                                RichText::new(format!("{} • {}", gpu.temp_c, gpu.graphics_clock))
                                    .size(FONT_CAPTION)
                                    .color(TEXT_SECONDARY),
                            );
                        } else {
                            ui.label(RichText::new("—").size(FONT_BODY).strong().color(TEXT_TERTIARY));
                            ui.label(RichText::new("Không đọc được GPU").size(FONT_CAPTION).color(TEXT_TERTIARY));
                        }
                    });

                    cols[2].vertical(|ui| {
                        ui.label(RichText::new("BỘ NHỚ RAM").size(FONT_CAPTION).color(TEXT_TERTIARY));
                        ui.add_space(SPACE_XS);
                        ui.label(
                            RichText::new(format!("{:.1} / {:.0} GB", hw.ram_used_gb, hw.ram_total_gb))
                                .size(FONT_BODY)
                                .strong()
                                .color(TEXT_PRIMARY),
                        );
                        ui.label(
                            RichText::new(format!("Cache game: {:.1} MB", hw.user_cache_mb))
                                .size(FONT_CAPTION)
                                .color(TEXT_SECONDARY),
                        );
                    });

                    cols[3].vertical(|ui| {
                        ui.label(RichText::new("POWER & VANGUARD").size(FONT_CAPTION).color(TEXT_TERTIARY));
                        ui.add_space(SPACE_XS);
                        ui.label(RichText::new(&hw.power_plan_name).size(FONT_BODY).strong().color(TEXT_PRIMARY));
                        ui.label(
                            RichText::new(format!("vgc (chỉ đọc): {}", hw.vanguard_service_status))
                                .size(FONT_CAPTION)
                                .color(TEXT_SECONDARY),
                        );
                    });
                });
            });

            ui.add_space(SPACE_MD);

            // Compact 10-Item Quick Status Grid (2 airy columns, zero stacked borders)
            fluent_card(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new("Tổng hợp 10 hạng mục tối ưu")
                            .size(FONT_SECTION)
                            .strong()
                            .color(TEXT_PRIMARY),
                    );
                    ui.with_layout(egui::Layout::right_to_left(Align::Center), |ui| {
                        let lock_txt = if hw.config_locked_readonly {
                            "GameUserSettings.ini: Đang khóa Read-Only"
                        } else {
                            "GameUserSettings.ini: Đang mở ghi (khuyên bật Read-Only)"
                        };
                        ui.label(
                            RichText::new(lock_txt)
                                .size(FONT_CAPTION)
                                .color(if hw.config_locked_readonly { SUCCESS_DOT } else { WARNING_DOT }),
                        );
                    });
                });
                ui.add_space(SPACE_MD);

                let items = [
                    ("Đồ họa UE5 ScalabilityGroups", hw.status.scalability_optimized),
                    ("Windows Game Mode", hw.status.game_mode_enabled),
                    ("DirectX High Performance GPU", hw.status.gpu_high_perf_set),
                    ("Tắt GameDVR / Ghi hình nền", hw.status.game_dvr_disabled),
                    ("Tắt Fullscreen Optimization & High DPI", hw.status.fullscreen_dpi_optimized),
                    ("MMCSS Gaming Scheduler", hw.status.mmcss_optimized),
                    ("IFEO CPU Priority High", hw.status.ifeo_high_priority_set),
                    ("Tắt CPU Power Throttling", hw.status.power_throttling_disabled),
                    ("Power Plan hiệu năng cao", hw.status.power_plan_high_perf),
                    ("SysMain & WSearch -> Manual", hw.status.background_services_manual),
                ];

                ui.columns(2, |cols| {
                    for (idx, (name, ok)) in items.iter().enumerate() {
                        let col = if idx < 5 { &mut cols[0] } else { &mut cols[1] };
                        col.horizontal(|ui| {
                            fluent_status_dot(ui, *ok, "Đạt", "Chưa bật");
                            ui.add_space(SPACE_XS);
                            ui.label(RichText::new(*name).size(FONT_BODY).color(TEXT_PRIMARY));
                        });
                        col.add_space(SPACE_XS);
                    }
                });
            });
        }
    }

    action
}

// ============================================================================
// Page 2: Tối ưu hóa (Windows 11 Settings Cards + Toggle Switches)
// ============================================================================
pub fn render_optimize(
    ui: &mut Ui,
    hw_state: &LoadState<HardwareSnapshot>,
    form: &mut OptimizerFormState,
    is_busy: bool,
    busy_label: Option<&str>,
) -> Option<ViewAction> {
    let mut action = None;

    ui.label(RichText::new("Tối ưu hóa").size(FONT_TITLE).strong().color(TEXT_PRIMARY));
    ui.label(
        RichText::new("Tự động sao lưu trước khi ghi • Giữ nguyên 100% độ phân giải, crosshair, sens & keybinds.")
            .size(FONT_CAPTION)
            .color(TEXT_TERTIARY),
    );
    ui.add_space(SPACE_BASE);

    let (is_admin, game_running, config_count, locked_ro, cache_mb, cache_dirs, st) = match hw_state {
        LoadState::Ready(hw) => (
            hw.is_admin,
            hw.valorant_running,
            hw.config_paths.len(),
            hw.config_locked_readonly,
            hw.user_cache_mb,
            hw.user_cache_dirs,
            hw.status.clone(),
        ),
        _ => (false, false, 0, false, 0.0, 0, Default::default()),
    };

    let can_user = !is_busy && !game_running;

    // Group 1: UE5 Graphics
    ui.label(
        RichText::new("Đồ họa Valorant (UE5)")
            .size(FONT_SECTION)
            .strong()
            .color(TEXT_SECONDARY),
    );
    ui.add_space(SPACE_XS);

    fluent_settings_row(
        ui,
        "Mức đồ họa [ScalabilityGroups]",
        "Hạ bóng, ánh sáng GI, phản chiếu & hiệu ứng xuống Low (0) để tăng mạnh Max FPS & 1% Low",
        |ui| {
            let changed = fluent_segmented(
                ui,
                &mut form.profile,
                &[
                    (OptimizationProfile::CompetitiveBalanced, "Cân bằng"),
                    (OptimizationProfile::UltraMaxFps, "Max FPS (0)"),
                    (OptimizationProfile::Custom, "Tùy chỉnh"),
                ],
            );
            if changed && form.profile != OptimizationProfile::Custom {
                form.custom = ScalabilitySettings::from_profile(form.profile);
            }
        },
    );
    ui.add_space(SPACE_XS);

    fluent_settings_row(
        ui,
        "Khóa chỉ đọc (Read-Only) cho GameUserSettings.ini",
        &format!(
            "Ngăn Valorant UE5 tự đặt lại đồ họa về mức 3 khi mở game • Hiện tại: {} ({} file)",
            if locked_ro { "Đang khóa" } else { "Đang mở" },
            config_count
        ),
        |ui| {
            let mut ro_val = form.lock_read_only;
            if fluent_toggle(ui, &mut ro_val, can_user).changed() {
                form.lock_read_only = ro_val;
            }
        },
    );
    ui.add_space(SPACE_XS);

    fluent_expander(
        ui,
        "ue5_custom_expander",
        "Chi tiết 10 thông số UE5 (sg.*)",
        "Mở rộng để xem hoặc tùy chỉnh từng thông số đồ họa riêng lẻ",
        form.profile == OptimizationProfile::Custom,
        |ui| {
            let editable = form.profile == OptimizationProfile::Custom;
            if !editable {
                ui.label(
                    RichText::new("Đang dùng cấu hình mẫu — chọn 'Tùy chỉnh' ở trên để tự sửa từng dòng.")
                        .size(FONT_CAPTION)
                        .color(TEXT_TERTIARY),
                );
                ui.add_space(SPACE_SM);
            }
            let preview = form.effective_settings();
            egui::Grid::new("fluent_sg_grid")
                .num_columns(2)
                .spacing([SPACE_LG, SPACE_SM])
                .show(ui, |ui| {
                    let rows: [(&str, u8, &mut u8); 10] = [
                        ("ViewDistanceQuality (Tầm nhìn xa)", preview.view_distance, &mut form.custom.view_distance),
                        ("AntiAliasingQuality (Khử răng cưa)", preview.anti_aliasing, &mut form.custom.anti_aliasing),
                        ("ShadowQuality (Đổ bóng)", preview.shadow, &mut form.custom.shadow),
                        ("GlobalIlluminationQuality (Ánh sáng GI)", preview.global_illumination, &mut form.custom.global_illumination),
                        ("ReflectionQuality (Phản chiếu)", preview.reflection, &mut form.custom.reflection),
                        ("PostProcessQuality (Hậu kỳ)", preview.post_process, &mut form.custom.post_process),
                        ("TextureQuality (Kết cấu)", preview.texture, &mut form.custom.texture),
                        ("EffectsQuality (Hiệu ứng skill)", preview.effects, &mut form.custom.effects),
                        ("FoliageQuality (Cây cối)", preview.foliage, &mut form.custom.foliage),
                        ("ShadingQuality (Bóng vật liệu)", preview.shading, &mut form.custom.shading),
                    ];
                    for (lbl, shown, target) in rows {
                        ui.label(RichText::new(lbl).size(FONT_BODY).color(TEXT_PRIMARY));
                        ui.horizontal(|ui| {
                            if editable {
                                for lvl in 0..=3u8 {
                                    ui.selectable_value(target, lvl, format!("{lvl}"));
                                }
                            } else {
                                ui.label(RichText::new(format!("Mức {shown}")).size(FONT_BODY).color(ACCENT));
                            }
                        });
                        ui.end_row();
                    }
                });
        },
    );

    ui.add_space(SPACE_BASE);

    // Group 2: User-Level Windows & Low Latency
    ui.label(
        RichText::new("Windows & Độ trễ thấp (Cấp User — Không cần Admin)")
            .size(FONT_SECTION)
            .strong()
            .color(TEXT_SECONDARY),
    );
    ui.add_space(SPACE_XS);

    fluent_settings_row(
        ui,
        "Game Mode, Tắt GameDVR & High Performance GPU",
        "Kích hoạt Game Mode, tắt quay nền GameDVR và gán GpuPreference=2 cho Valorant",
        |ui| {
            fluent_status_dot(
                ui,
                st.game_mode_enabled && st.game_dvr_disabled && st.gpu_high_perf_set,
                "Đã tối ưu",
                "Chưa đầy đủ",
            );
        },
    );
    ui.add_space(SPACE_XS);

    fluent_settings_row(
        ui,
        "Tắt Fullscreen Optimization & High DPI Override",
        "Đặt cờ AppCompatFlags (~ DISABLEDXMAXIMIZEDWINDOWEDMODE HIGHDPIAWARE) cho Exclusive Fullscreen sạch",
        |ui| {
            fluent_status_dot(ui, st.fullscreen_dpi_optimized, "Đã bật", "Chưa bật");
        },
    );
    ui.add_space(SPACE_XS);

    fluent_settings_row(
        ui,
        "Dọn bộ nhớ đệm người dùng Valorant (Webcache & Logs)",
        &format!(
            "Xóa an toàn webcache*/Logs/Crashes trong AppData (không chạm Config) • Hiện có {:.1} MB ({} thư mục)",
            cache_mb, cache_dirs
        ),
        |ui| {
            if fluent_secondary_button(ui, "Dọn cache", can_user && cache_dirs > 0).clicked() {
                action = Some(ViewAction::CleanValorantCache);
            }
        },
    );
    ui.add_space(SPACE_SM);

    ui.horizontal(|ui| {
        let lbl = if is_busy {
            busy_label.unwrap_or("Đang áp dụng...")
        } else {
            "Áp dụng tối ưu Cấp User"
        };
        if fluent_primary_button(ui, lbl, can_user).clicked() {
            action = Some(ViewAction::ApplyUserOptimizations);
        }
        ui.add_space(SPACE_SM);
        let ro_btn = if locked_ro {
            "Mở khóa Read-Only ngay"
        } else {
            "Khóa Read-Only ngay"
        };
        if fluent_secondary_button(ui, ro_btn, can_user && config_count > 0).clicked() {
            action = Some(ViewAction::RequestConfirm(
                PendingConfirmAction::ToggleReadOnlyLock { lock: !locked_ro },
            ));
        }
    });

    ui.add_space(SPACE_LG);

    // Group 3: System / Admin Level
    ui.label(
        RichText::new("Hệ thống & Lập lịch CPU (Cấp Administrator)")
            .size(FONT_SECTION)
            .strong()
            .color(TEXT_SECONDARY),
    );
    ui.add_space(SPACE_XS);

    fluent_settings_row(
        ui,
        "MMCSS Gaming Scheduler & IFEO CPU Priority High",
        "SystemResponsiveness=10, NetworkThrottling=Off, Tasks\\Games=High, CpuPriorityClass=3 (không chạm Vanguard)",
        |ui| {
            fluent_status_dot(
                ui,
                st.mmcss_optimized && st.ifeo_high_priority_set,
                "Đã tối ưu",
                "Chưa tối ưu",
            );
        },
    );
    ui.add_space(SPACE_XS);

    fluent_settings_row(
        ui,
        "Tắt Windows CPU Power Throttling (PowerThrottlingOff=1)",
        "Ngăn Windows tự giảm xung/ưu tiên luồng phụ trên CPU Intel thế hệ 12/13/14",
        |ui| {
            fluent_status_dot(ui, st.power_throttling_disabled, "Đã tắt", "Chưa tắt");
        },
    );
    ui.add_space(SPACE_XS);

    fluent_settings_row(
        ui,
        "Power Plan hiệu năng cao nhất có sẵn",
        "Tự động chọn Revision Ultra / Ultimate / High Performance mà không tạo bản sao rác",
        |ui| {
            fluent_toggle(ui, &mut form.admin_best_power_plan, !is_busy);
        },
    );
    ui.add_space(SPACE_XS);

    fluent_settings_row(
        ui,
        "Chuyển SysMain & Windows Search (WSearch) sang Manual",
        "Giảm đọc/ghi SSD ngầm gây tụt 1% Low giữa trận (hoàn tác lại Automatic được 100%)",
        |ui| {
            fluent_toggle(ui, &mut form.admin_include_services, !is_busy);
        },
    );
    ui.add_space(SPACE_SM);

    ui.horizontal(|ui| {
        if is_admin {
            let lbl = if is_busy {
                busy_label.unwrap_or("Đang áp dụng...")
            } else {
                "Áp dụng tối ưu Cấp Admin"
            };
            if fluent_primary_button(ui, lbl, !is_busy).clicked() {
                action = Some(ViewAction::ApplyAdminOptimizations);
            }
        } else {
            if fluent_primary_button(ui, "Mở quyền Admin (UAC)", !is_busy).clicked() {
                action = Some(ViewAction::RelaunchAdmin);
            }
            ui.add_space(SPACE_SM);
            ui.label(
                RichText::new("Mở hộp thoại UAC chuẩn của Windows để áp dụng nhóm tối ưu hệ thống.")
                    .size(FONT_CAPTION)
                    .color(TEXT_TERTIARY),
            );
        }
    });

    action
}

// ============================================================================
// Page 3: Trước trận (Pre-Match Booster & 1-Click Launch)
// ============================================================================
pub fn render_prematch(
    ui: &mut Ui,
    booster_state: &LoadState<Vec<BoosterProcessGroup>>,
    selected_names: &mut HashSet<String>,
    game_running: bool,
    is_busy: bool,
) -> Option<ViewAction> {
    let mut action = None;

    ui.horizontal(|ui| {
        ui.vertical(|ui| {
            ui.label(RichText::new("Trước trận").size(FONT_TITLE).strong().color(TEXT_PRIMARY));
            ui.label(
                RichText::new("Giảm tải ứng dụng nền ngoài hệ thống trước khi bắn • Tiến trình Windows, NVIDIA & Riot Vanguard được bảo vệ cứng.")
                    .size(FONT_CAPTION)
                    .color(TEXT_TERTIARY),
            );
        });
        ui.with_layout(egui::Layout::right_to_left(Align::Center), |ui| {
            if fluent_secondary_button(ui, "Quét lại", !is_busy).clicked() {
                action = Some(ViewAction::RefreshBooster);
            }
        });
    });
    ui.add_space(SPACE_BASE);

    // Collect currently selected (name, pids)
    let selected_items: Vec<(String, Vec<u32>)> = match booster_state {
        LoadState::Ready(groups) => groups
            .iter()
            .filter(|g| selected_names.contains(&g.process_name))
            .map(|g| (g.process_name.clone(), g.pids.clone()))
            .collect(),
        _ => Vec::new(),
    };

    // Hero Launch Card
    fluent_settings_row(
        ui,
        "Boost & Mở Valorant (Chế độ 0% Overhead)",
        "Hạ ưu tiên các ứng dụng nền đã chọn -> Mở Valorant chính thống qua Riot Client -> Tự đóng VALB",
        |ui| {
            if fluent_primary_button(ui, "Boost & Mở Valorant", !is_busy && !game_running).clicked() {
                action = Some(ViewAction::BoostAndLaunchValorant {
                    items: selected_items.clone(),
                });
            }
            ui.add_space(SPACE_SM);
            if fluent_secondary_button(ui, "Chỉ đóng VALB", !is_busy).clicked() {
                action = Some(ViewAction::CloseAppForMatch);
            }
        },
    );

    ui.add_space(SPACE_MD);

    match booster_state {
        LoadState::Loading => {
            skeleton_card(ui, 200.0, "Đang quét ứng dụng nền tiêu thụ RAM...");
        }
        LoadState::Empty(msg) => {
            if empty_state_panel(ui, "Hệ thống đang rất gọn", msg, "Quét lại") {
                action = Some(ViewAction::RefreshBooster);
            }
        }
        LoadState::Error(err) => {
            if error_state_panel(ui, "Không thể quét danh sách ứng dụng", err, "Thử lại") {
                action = Some(ViewAction::RefreshBooster);
            }
        }
        LoadState::Ready(groups) => {
            fluent_card(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new(format!("Ứng dụng nền đang chạy ({})", groups.len()))
                            .size(FONT_SECTION)
                            .strong()
                            .color(TEXT_PRIMARY),
                    );
                    ui.with_layout(egui::Layout::right_to_left(Align::Center), |ui| {
                        let has_sel = !selected_items.is_empty() && !is_busy;
                        if fluent_danger_button(ui, "Đóng đã chọn...", has_sel).clicked() {
                            action = Some(ViewAction::RequestConfirm(
                                PendingConfirmAction::CloseBackgroundApps {
                                    items: selected_items.clone(),
                                },
                            ));
                        }
                        ui.add_space(SPACE_SM);
                        if fluent_secondary_button(ui, "Hạ ưu tiên CPU", has_sel).clicked() {
                            action = Some(ViewAction::LowerPrioritySelected {
                                items: selected_items.clone(),
                            });
                        }
                    });
                });

                ui.add_space(SPACE_SM);
                ui.separator();

                for (i, g) in groups.iter().enumerate() {
                    if i > 0 {
                        ui.separator();
                    }
                    let mut checked = selected_names.contains(&g.process_name);
                    ui.horizontal(|ui| {
                        if ui.checkbox(&mut checked, "").changed() {
                            if checked {
                                selected_names.insert(g.process_name.clone());
                            } else {
                                selected_names.remove(&g.process_name);
                            }
                        }
                        ui.label(RichText::new(&g.process_name).size(FONT_BODY).strong().color(TEXT_PRIMARY));
                        ui.label(
                            RichText::new(format!("{} tiến trình", g.instance_count))
                                .size(FONT_CAPTION)
                                .color(TEXT_TERTIARY),
                        );
                        ui.with_layout(egui::Layout::right_to_left(Align::Center), |ui| {
                            let color = if g.total_ram_mb >= 800.0 {
                                DANGER_DOT
                            } else if g.total_ram_mb >= 250.0 {
                                WARNING_DOT
                            } else {
                                TEXT_SECONDARY
                            };
                            ui.label(
                                RichText::new(format!("{:.0} MB", g.total_ram_mb))
                                    .size(FONT_BODY)
                                    .strong()
                                    .color(color),
                            );
                        });
                    });
                }
            });
        }
    }

    action
}

// ============================================================================
// Page 4: Sao lưu & Hướng dẫn (Backups + Collapsible NVIDIA/BIOS Expanders)
// ============================================================================
pub fn render_backups_and_guide(
    ui: &mut Ui,
    backups_state: &LoadState<Vec<BackupSummary>>,
    checklist: &mut ChecklistState,
    is_admin: bool,
    game_running: bool,
    is_busy: bool,
) -> Option<ViewAction> {
    let mut action = None;

    ui.horizontal(|ui| {
        ui.vertical(|ui| {
            ui.label(RichText::new("Sao lưu & Hướng dẫn").size(FONT_TITLE).strong().color(TEXT_PRIMARY));
            ui.label(
                RichText::new("Khôi phục nguyên trạng 100% từ D:\\VALB\\backups\\ và danh mục chỉnh tay NVIDIA / BIOS.")
                    .size(FONT_CAPTION)
                    .color(TEXT_TERTIARY),
            );
        });
        ui.with_layout(egui::Layout::right_to_left(Align::Center), |ui| {
            if fluent_secondary_button(ui, "Làm mới", !is_busy).clicked() {
                action = Some(ViewAction::RefreshAll);
            }
        });
    });
    ui.add_space(SPACE_BASE);

    // Section 1: Backups
    ui.label(
        RichText::new("Điểm khôi phục (Backup Manifest)")
            .size(FONT_SECTION)
            .strong()
            .color(TEXT_SECONDARY),
    );
    ui.add_space(SPACE_XS);

    match backups_state {
        LoadState::Loading => {
            skeleton_card(ui, 130.0, "Đang đọc danh sách sao lưu...");
        }
        LoadState::Empty(msg) => {
            if empty_state_panel(ui, "Chưa có bản sao lưu nào", msg, "Mở trang Tối ưu hóa") {
                action = Some(ViewAction::SwitchTab(ActiveTab::Optimize));
            }
        }
        LoadState::Error(err) => {
            if error_state_panel(ui, "Không thể đọc thư mục sao lưu", err, "Thử lại") {
                action = Some(ViewAction::RefreshAll);
            }
        }
        LoadState::Ready(list) => {
            for b in list {
                let scope_label = if b.scope == "admin" { "Cấp Admin" } else { "Cấp User" };
                let subtitle = format!(
                    "{} • {} file config • {} khóa Registry • {} dịch vụ",
                    scope_label, b.file_count, b.reg_count, b.service_count
                );
                fluent_settings_row(ui, &b.folder_name, &subtitle, |ui| {
                    if b.scope == "admin" && !is_admin {
                        if fluent_secondary_button(ui, "Mở Admin để khôi phục", !is_busy).clicked() {
                            action = Some(ViewAction::RelaunchAdmin);
                        }
                    } else if fluent_danger_button(ui, "Khôi phục", !is_busy && !game_running).clicked() {
                        action = Some(ViewAction::RequestConfirm(
                            PendingConfirmAction::RestoreBackup {
                                manifest_path: b.manifest_path.to_string_lossy().to_string(),
                                label: b.folder_name.clone(),
                            },
                        ));
                    }
                });
                ui.add_space(SPACE_XS);
            }
        }
    }

    ui.add_space(SPACE_LG);

    // Section 2: Collapsible NVIDIA / In-game / BIOS Guide
    let done_count = checklist.items.iter().filter(|&&v| v).count();
    ui.horizontal(|ui| {
        ui.label(
            RichText::new("Hướng dẫn chỉnh tay NVIDIA, In-Game & BIOS")
                .size(FONT_SECTION)
                .strong()
                .color(TEXT_SECONDARY),
        );
        ui.with_layout(egui::Layout::right_to_left(Align::Center), |ui| {
            ui.label(
                RichText::new(format!("Hoàn thành {done_count} / {}", checklist.items.len()))
                    .size(FONT_CAPTION)
                    .color(ACCENT),
            );
        });
    });
    ui.add_space(SPACE_XS);
    ui.add(
        ProgressBar::new(done_count as f32 / checklist.items.len() as f32)
            .desired_height(5.0)
            .rounding(Rounding::same(3.0))
            .fill(ACCENT),
    );
    ui.add_space(SPACE_SM);

    let render_check_items = |ui: &mut Ui, checklist: &mut ChecklistState, range: &[(usize, &str, &str)]| {
        for (pos, &(idx, title, desc)) in range.iter().enumerate() {
            if pos > 0 {
                ui.add_space(SPACE_XS);
            }
            ui.horizontal(|ui| {
                ui.checkbox(&mut checklist.items[idx], "");
                ui.vertical(|ui| {
                    ui.label(
                        RichText::new(title)
                            .size(FONT_BODY)
                            .color(if checklist.items[idx] { SUCCESS_DOT } else { TEXT_PRIMARY }),
                    );
                    ui.label(RichText::new(desc).size(FONT_CAPTION).color(TEXT_TERTIARY));
                });
            });
        }
    };

    fluent_expander(
        ui,
        "guide_ingame",
        "1. Cài đặt trong game Valorant (UE5)",
        "Multithreaded Rendering, NVIDIA Reflex & hiệu ứng hình ảnh",
        false,
        |ui| {
            render_check_items(
                ui,
                checklist,
                &[
                    (0, "Multithreaded Rendering = ON", "Bắt buộc bật để dùng trọn toàn bộ nhân/luồng CPU (tắt sẽ mất 30–50% FPS)."),
                    (1, "NVIDIA Reflex Low Latency = On + Boost", "Giảm độ trễ hàng đợi khung hình tối đa khi bị giới hạn CPU."),
                    (2, "Tắt VSync, Vignette, Bloom, Distortion, Cast Shadows, Improve Clarity", "Loại bỏ hậu kỳ thừa và giữ khung hình phẳng khi combat nhiều smoke/skill."),
                ],
            );
        },
    );
    ui.add_space(SPACE_XS);

    fluent_expander(
        ui,
        "guide_nvidia",
        "2. NVIDIA Control Panel (RTX 2080 SUPER)",
        "Tránh xung đột Low Latency Mode với Reflex và mở rộng Shader Cache",
        false,
        |ui| {
            render_check_items(
                ui,
                checklist,
                &[
                    (3, "Program Settings -> VALORANT: Low Latency Mode = Off", "Vì đã bật NVIDIA Reflex trong game — tránh xung đột frame-pacing."),
                    (4, "Power = Prefer Maximum Performance, Texture Quality = High Performance, Threaded Opt = On", "Giữ xung boost ổn định và đặt Preferred Refresh Rate = Highest available (240Hz)."),
                    (5, "Global Settings: Shader Cache Size = 10 GB hoặc Unlimited", "Tránh UE5 phải biên dịch lại shader giữa trận gây khựng 1% Low."),
                ],
            );
        },
    );
    ui.add_space(SPACE_XS);

    fluent_expander(
        ui,
        "guide_bios",
        "3. BIOS Mainboard MSI & Ứng dụng nền",
        "CPU Cooler Tuning (PL1/PL2) cho i5-13400F và tối ưu Chrome/Vesktop",
        false,
        |ui| {
            render_check_items(
                ui,
                checklist,
                &[
                    (6, "BIOS MSI (OC -> CPU Cooler Tuning): Chuyển từ Boxed (65W) sang Tower / Water Cooler", "Ngăn bóp xung Power Limit Throttling, giữ full 4.1 GHz all-core (nhiệt < 80°C)."),
                    (7, "Tắt Hardware Acceleration trong Vesktop & tắt Background Apps trong Chrome", "Giảm tranh chấp CPU/RAM khi chạy song song với Valorant."),
                ],
            );
        },
    );

    action
}

// ============================================================================
// 2-Step Confirmation Modal (Windows 11 ContentDialog style + Esc to cancel)
// ============================================================================
pub fn render_confirm_modal(
    ctx: &egui::Context,
    pending: &PendingConfirmAction,
) -> Option<bool> {
    if ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
        return Some(false);
    }

    let mut decision: Option<bool> = None;

    let screen = ctx.screen_rect();
    egui::Area::new(egui::Id::new("valb_fluent_backdrop"))
        .fixed_pos(screen.min)
        .order(egui::Order::Middle)
        .show(ctx, |ui| {
            ui.allocate_exact_size(screen.size(), egui::Sense::click());
            ui.painter().rect_filled(
                screen,
                Rounding::ZERO,
                egui::Color32::from_rgba_unmultiplied(0, 0, 0, 150),
            );
        });

    let (title, body, confirm_txt, is_destructive) = match pending {
        PendingConfirmAction::RestoreBackup { label, .. } => (
            "Khôi phục bản sao lưu?",
            format!(
                "Toàn bộ file cấu hình, Registry và dịch vụ sẽ được đưa về đúng trạng thái của bản '{}'.",
                label
            ),
            "Khôi phục",
            true,
        ),
        PendingConfirmAction::CloseBackgroundApps { items } => {
            let names: Vec<&str> = items.iter().map(|(n, _)| n.as_str()).collect();
            (
                "Đóng ứng dụng nền đã chọn?",
                format!(
                    "Các ứng dụng sau sẽ được đóng để giải phóng RAM/CPU:\n• {}\n\nHãy đảm bảo bạn đã lưu dữ liệu đang làm dở.",
                    names.join("\n• ")
                ),
                "Đóng ứng dụng",
                true,
            )
        }
        PendingConfirmAction::ToggleReadOnlyLock { lock } => (
            if *lock {
                "Khóa chỉ đọc GameUserSettings.ini?"
            } else {
                "Mở khóa ghi GameUserSettings.ini?"
            },
            if *lock {
                "Giúp ngăn Valorant UE5 tự đặt lại đồ họa về mức 3 mỗi khi vào game. Bạn có thể mở khóa lại bất cứ lúc nào khi muốn đổi độ phân giải."
                    .to_string()
            } else {
                "Cho phép Valorant lưu lại các thay đổi độ phân giải và đồ họa từ trong game.".to_string()
            },
            if *lock { "Khóa ngay" } else { "Mở khóa" },
            false,
        ),
    };

    egui::Window::new(title)
        .title_bar(false)
        .collapsible(false)
        .resizable(false)
        .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
        .fixed_size([440.0, 160.0])
        .order(egui::Order::Foreground)
        .frame(
            Frame::none()
                .fill(BG_CARD)
                .stroke(Stroke::new(1.0_f32, BORDER_SUBTLE))
                .rounding(Rounding::same(8.0))
                .inner_margin(Margin::same(SPACE_LG)),
        )
        .show(ctx, |ui| {
            ui.label(RichText::new(title).size(FONT_SUBTITLE).strong().color(TEXT_PRIMARY));
            ui.add_space(SPACE_SM);
            ui.label(RichText::new(body).size(FONT_BODY).color(TEXT_SECONDARY));
            ui.add_space(SPACE_LG);
            ui.horizontal(|ui| {
                ui.label(RichText::new("Esc để hủy").size(FONT_CAPTION).color(TEXT_TERTIARY));
                ui.with_layout(egui::Layout::right_to_left(Align::Center), |ui| {
                    let ok = if is_destructive {
                        fluent_danger_button(ui, confirm_txt, true).clicked()
                    } else {
                        fluent_primary_button(ui, confirm_txt, true).clicked()
                    };
                    if ok {
                        decision = Some(true);
                    }
                    ui.add_space(SPACE_SM);
                    if fluent_secondary_button(ui, "Hủy", true).clicked() {
                        decision = Some(false);
                    }
                });
            });
        });

    decision
}

// ============================================================================
// Floating Fluent Toast Notification
// ============================================================================
pub fn render_toast(ctx: &egui::Context, toast: &ToastMessage) -> bool {
    let mut dismissed = false;
    let (bg, border, dot) = match toast.kind {
        ToastKind::Success => (SUCCESS_BG, SUCCESS_BORDER, SUCCESS_DOT),
        ToastKind::Warning => (WARNING_BG, WARNING_BORDER, WARNING_DOT),
        ToastKind::Error => (DANGER_BG, DANGER_BORDER, DANGER_DOT),
        ToastKind::Info => (INFO_BG, INFO_BORDER, ACCENT),
    };

    egui::Area::new(egui::Id::new("valb_fluent_toast"))
        .anchor(egui::Align2::RIGHT_BOTTOM, [-SPACE_BASE, -SPACE_BASE])
        .order(egui::Order::Foreground)
        .show(ctx, |ui| {
            Frame::none()
                .fill(bg)
                .stroke(Stroke::new(1.0_f32, border))
                .rounding(Rounding::same(8.0))
                .inner_margin(Margin::symmetric(SPACE_MD, SPACE_MD - 2.0))
                .show(ui, |ui| {
                    ui.set_max_width(400.0);
                    ui.horizontal(|ui| {
                        ui.vertical(|ui| {
                            ui.label(RichText::new(&toast.title).size(FONT_BODY).strong().color(dot));
                            ui.label(RichText::new(&toast.detail).size(FONT_CAPTION).color(TEXT_PRIMARY));
                        });
                        ui.add_space(SPACE_SM);
                        if ui
                            .add(
                                egui::Button::new(RichText::new("×").size(16.0).color(TEXT_SECONDARY))
                                    .fill(egui::Color32::TRANSPARENT)
                                    .stroke(Stroke::NONE),
                            )
                            .clicked()
                        {
                            dismissed = true;
                        }
                    });
                });
        });

    dismissed
}
