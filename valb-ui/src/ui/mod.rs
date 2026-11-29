pub mod dwm;
pub mod state;
pub mod theme;
pub mod views;

use crate::core::backup::{default_backup_root, list_backups, BackupSummary};
use crate::core::config::{discover_valorant_config_paths, set_configs_read_only, ScalabilitySettings};
use crate::core::system::{
    apply_admin_optimizations, apply_user_optimizations, clean_valorant_user_cache,
    close_process_group_safely, launch_valorant_via_riot_client, list_booster_candidates,
    lower_process_group_priority, relaunch_as_administrator, restore_full_backup,
    BoosterProcessGroup,
};
use crate::core::telemetry::{collect_hardware_snapshot, HardwareSnapshot};
use crate::ui::dwm::apply_win11_dark_frame;
use crate::ui::state::{ActiveTab, LoadState, PendingConfirmAction, ToastKind, UiController};
use crate::ui::theme::{
    apply_fluent_theme, configure_fluent_fonts, fluent_nav_item, BG_MICA, BG_NAV, BORDER_SUBTLE,
    FONT_CAPTION, SPACE_BASE, SPACE_MD, SPACE_SM, SPACE_XS, SUCCESS_DOT,
    TEXT_PRIMARY, TEXT_SECONDARY, TEXT_TERTIARY, WARNING_DOT,
};
use crate::ui::views::{
    render_backups_and_guide, render_confirm_modal, render_home, render_optimize, render_prematch,
    render_toast, ChecklistState, OptimizerFormState, ViewAction,
};
use egui::{Frame, Margin, RichText, Stroke};
use std::collections::HashSet;
use std::path::PathBuf;
use std::sync::mpsc::{self, Receiver, Sender};
use std::thread;
use std::time::{SystemTime, UNIX_EPOCH};

enum WorkerCommand {
    RefreshAll {
        backup_root: PathBuf,
    },
    RefreshBooster,
    ApplyUser {
        settings: ScalabilitySettings,
        lock_read_only: bool,
        backup_root: PathBuf,
    },
    ApplyAdmin {
        include_services: bool,
        best_power_plan: bool,
        backup_root: PathBuf,
    },
    CleanCache {
        backup_root: PathBuf,
    },
    RestoreBackup {
        manifest_path: PathBuf,
        backup_root: PathBuf,
    },
    ToggleReadOnly {
        lock: bool,
        backup_root: PathBuf,
    },
    LowerPriority {
        items: Vec<(String, Vec<u32>)>,
    },
    CloseApps {
        items: Vec<(String, Vec<u32>)>,
    },
    BoostAndLaunch {
        items: Vec<(String, Vec<u32>)>,
    },
}

enum WorkerEvent {
    AllRefreshed {
        hw: HardwareSnapshot,
        backups: Result<Vec<BackupSummary>, String>,
        booster: Vec<BoosterProcessGroup>,
    },
    BoosterRefreshed(Vec<BoosterProcessGroup>),
    ActionFinished {
        ok: bool,
        title: String,
        detail: String,
        hw: Option<HardwareSnapshot>,
        backups: Option<Result<Vec<BackupSummary>, String>>,
        booster: Option<Vec<BoosterProcessGroup>>,
        close_window: bool,
    },
}

fn now_epoch_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

pub struct ValbApp {
    ctrl: UiController,
    dwm_applied: bool,
    logo_texture: Option<egui::TextureHandle>,
    hw_state: LoadState<HardwareSnapshot>,
    backups_state: LoadState<Vec<BackupSummary>>,
    booster_state: LoadState<Vec<BoosterProcessGroup>>,
    form: OptimizerFormState,
    checklist: ChecklistState,
    selected_booster_apps: HashSet<String>,
    backup_root: PathBuf,
    cmd_tx: Sender<WorkerCommand>,
    evt_rx: Receiver<WorkerEvent>,
}

impl ValbApp {
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        configure_fluent_fonts(&cc.egui_ctx);
        apply_fluent_theme(&cc.egui_ctx);

        let logo_texture = eframe::icon_data::from_png_bytes(include_bytes!("../../assets/icon.png"))
            .ok()
            .map(|icon| {
                let img = egui::ColorImage::from_rgba_unmultiplied(
                    [icon.width as usize, icon.height as usize],
                    &icon.rgba,
                );
                cc.egui_ctx
                    .load_texture("valb_brand_logo", img, egui::TextureOptions::LINEAR)
            });

        let (cmd_tx, cmd_rx) = mpsc::channel::<WorkerCommand>();
        let (evt_tx, evt_rx) = mpsc::channel::<WorkerEvent>();
        let ctx_clone = cc.egui_ctx.clone();

        thread::spawn(move || {
            while let Ok(cmd) = cmd_rx.recv() {
                match cmd {
                    WorkerCommand::RefreshAll { backup_root } => {
                        let hw = collect_hardware_snapshot();
                        let backups = list_backups(&backup_root);
                        let booster = list_booster_candidates();
                        let _ = evt_tx.send(WorkerEvent::AllRefreshed { hw, backups, booster });
                    }
                    WorkerCommand::RefreshBooster => {
                        let booster = list_booster_candidates();
                        let _ = evt_tx.send(WorkerEvent::BoosterRefreshed(booster));
                    }
                    WorkerCommand::ApplyUser {
                        settings,
                        lock_read_only,
                        backup_root,
                    } => match apply_user_optimizations(&settings, lock_read_only, &backup_root) {
                        Ok(report) => {
                            let hw = collect_hardware_snapshot();
                            let backups = list_backups(&backup_root);
                            let _ = evt_tx.send(WorkerEvent::ActionFinished {
                                ok: true,
                                title: "Tối ưu Cấp User hoàn tất".to_string(),
                                detail: report.actions_applied.join(" "),
                                hw: Some(hw),
                                backups: Some(backups),
                                booster: None,
                                close_window: false,
                            });
                        }
                        Err(e) => {
                            let _ = evt_tx.send(WorkerEvent::ActionFinished {
                                ok: false,
                                title: "Không thể áp dụng Tối ưu User".to_string(),
                                detail: e,
                                hw: None,
                                backups: None,
                                booster: None,
                                close_window: false,
                            });
                        }
                    },
                    WorkerCommand::ApplyAdmin {
                        include_services,
                        best_power_plan,
                        backup_root,
                    } => match apply_admin_optimizations(
                        include_services,
                        best_power_plan,
                        &backup_root,
                    ) {
                        Ok(report) => {
                            let hw = collect_hardware_snapshot();
                            let backups = list_backups(&backup_root);
                            let _ = evt_tx.send(WorkerEvent::ActionFinished {
                                ok: true,
                                title: "Tối ưu Cấp Admin hoàn tất".to_string(),
                                detail: format!(
                                    "{} Khởi động lại máy để đạt hiệu lực tối đa.",
                                    report.actions_applied.join(" ")
                                ),
                                hw: Some(hw),
                                backups: Some(backups),
                                booster: None,
                                close_window: false,
                            });
                        }
                        Err(e) => {
                            let _ = evt_tx.send(WorkerEvent::ActionFinished {
                                ok: false,
                                title: "Không thể áp dụng Tối ưu Admin".to_string(),
                                detail: e,
                                hw: None,
                                backups: None,
                                booster: None,
                                close_window: false,
                            });
                        }
                    },
                    WorkerCommand::CleanCache { backup_root } => match clean_valorant_user_cache() {
                        Ok((dirs, mb)) => {
                            let hw = collect_hardware_snapshot();
                            let backups = list_backups(&backup_root);
                            let _ = evt_tx.send(WorkerEvent::ActionFinished {
                                ok: true,
                                title: "Đã dọn cache Valorant an toàn".to_string(),
                                detail: format!(
                                    "Đã dọn {} thư mục webcache/Logs, giải phóng {:.1} MB (giữ nguyên 100% Config).",
                                    dirs, mb
                                ),
                                hw: Some(hw),
                                backups: Some(backups),
                                booster: None,
                                close_window: false,
                            });
                        }
                        Err(e) => {
                            let _ = evt_tx.send(WorkerEvent::ActionFinished {
                                ok: false,
                                title: "Không thể dọn cache".to_string(),
                                detail: e,
                                hw: None,
                                backups: None,
                                booster: None,
                                close_window: false,
                            });
                        }
                    },
                    WorkerCommand::RestoreBackup {
                        manifest_path,
                        backup_root,
                    } => match restore_full_backup(&manifest_path) {
                        Ok(msg) => {
                            let hw = collect_hardware_snapshot();
                            let backups = list_backups(&backup_root);
                            let _ = evt_tx.send(WorkerEvent::ActionFinished {
                                ok: true,
                                title: "Khôi phục thành công".to_string(),
                                detail: msg,
                                hw: Some(hw),
                                backups: Some(backups),
                                booster: None,
                                close_window: false,
                            });
                        }
                        Err(e) => {
                            let _ = evt_tx.send(WorkerEvent::ActionFinished {
                                ok: false,
                                title: "Không thể khôi phục sao lưu".to_string(),
                                detail: e,
                                hw: None,
                                backups: None,
                                booster: None,
                                close_window: false,
                            });
                        }
                    },
                    WorkerCommand::ToggleReadOnly { lock, backup_root } => {
                        let paths = discover_valorant_config_paths();
                        match set_configs_read_only(&paths, lock) {
                            Ok(n) => {
                                let hw = collect_hardware_snapshot();
                                let backups = list_backups(&backup_root);
                                let _ = evt_tx.send(WorkerEvent::ActionFinished {
                                    ok: true,
                                    title: if lock {
                                        "Đã khóa Read-Only".to_string()
                                    } else {
                                        "Đã mở khóa ghi INI".to_string()
                                    },
                                    detail: format!("Đã cập nhật {} file GameUserSettings.ini.", n),
                                    hw: Some(hw),
                                    backups: Some(backups),
                                    booster: None,
                                    close_window: false,
                                });
                            }
                            Err(e) => {
                                let _ = evt_tx.send(WorkerEvent::ActionFinished {
                                    ok: false,
                                    title: "Lỗi thay đổi Read-Only".to_string(),
                                    detail: e,
                                    hw: None,
                                    backups: None,
                                    booster: None,
                                    close_window: false,
                                });
                            }
                        }
                    }
                    WorkerCommand::LowerPriority { items } => {
                        let mut total_changed = 0usize;
                        let mut first_err: Option<String> = None;
                        for (name, pids) in &items {
                            match lower_process_group_priority(name, pids) {
                                Ok(c) => total_changed += c,
                                Err(e) => {
                                    if first_err.is_none() {
                                        first_err = Some(e);
                                    }
                                }
                            }
                        }
                        let booster = list_booster_candidates();
                        let _ = evt_tx.send(WorkerEvent::ActionFinished {
                            ok: first_err.is_none(),
                            title: if first_err.is_none() {
                                "Đã hạ ưu tiên CPU".to_string()
                            } else {
                                "Cảnh báo bảo vệ tiến trình".to_string()
                            },
                            detail: first_err.unwrap_or_else(|| {
                                format!("Đã chuyển {} tiến trình nền xuống BelowNormal.", total_changed)
                            }),
                            hw: None,
                            backups: None,
                            booster: Some(booster),
                            close_window: false,
                        });
                    }
                    WorkerCommand::CloseApps { items } => {
                        let mut total_closed = 0usize;
                        let mut first_err: Option<String> = None;
                        for (name, pids) in &items {
                            match close_process_group_safely(name, pids) {
                                Ok(c) => total_closed += c,
                                Err(e) => {
                                    if first_err.is_none() {
                                        first_err = Some(e);
                                    }
                                }
                            }
                        }
                        let booster = list_booster_candidates();
                        let hw = collect_hardware_snapshot();
                        let _ = evt_tx.send(WorkerEvent::ActionFinished {
                            ok: first_err.is_none(),
                            title: if first_err.is_none() {
                                "Đã đóng ứng dụng nền".to_string()
                            } else {
                                "Một số tiến trình được bảo vệ".to_string()
                            },
                            detail: first_err.unwrap_or_else(|| {
                                format!("Đã giải phóng {} tiến trình nền an toàn.", total_closed)
                            }),
                            hw: Some(hw),
                            backups: None,
                            booster: Some(booster),
                            close_window: false,
                        });
                    }
                    WorkerCommand::BoostAndLaunch { items } => {
                        for (name, pids) in &items {
                            let _ = lower_process_group_priority(name, pids);
                        }
                        match launch_valorant_via_riot_client() {
                            Ok(()) => {
                                let _ = evt_tx.send(WorkerEvent::ActionFinished {
                                    ok: true,
                                    title: "Đang mở Valorant...".to_string(),
                                    detail: "VALB sẽ tự đóng để giữ 0% RAM/CPU khi vào trận.".to_string(),
                                    hw: None,
                                    backups: None,
                                    booster: None,
                                    close_window: true,
                                });
                            }
                            Err(e) => {
                                let _ = evt_tx.send(WorkerEvent::ActionFinished {
                                    ok: false,
                                    title: "Không thể mở Riot Client".to_string(),
                                    detail: e,
                                    hw: None,
                                    backups: None,
                                    booster: None,
                                    close_window: false,
                                });
                            }
                        }
                    }
                }
                ctx_clone.request_repaint();
            }
        });

        let backup_root = default_backup_root();
        let _ = cmd_tx.send(WorkerCommand::RefreshAll {
            backup_root: backup_root.clone(),
        });

        Self {
            ctrl: UiController::default(),
            dwm_applied: false,
            logo_texture,
            hw_state: LoadState::Loading,
            backups_state: LoadState::Loading,
            booster_state: LoadState::Loading,
            form: OptimizerFormState::default(),
            checklist: ChecklistState::default(),
            selected_booster_apps: HashSet::new(),
            backup_root,
            cmd_tx,
            evt_rx,
        }
    }

    fn apply_backups_result(&mut self, res: Result<Vec<BackupSummary>, String>) {
        self.backups_state = match res {
            Ok(list) if list.is_empty() => LoadState::Empty(
                "Bản sao lưu sẽ tự động được tạo trước mỗi lần bạn bấm Áp dụng tối ưu.".to_string(),
            ),
            Ok(list) => LoadState::Ready(list),
            Err(e) => LoadState::Error(e),
        };
    }

    fn apply_booster_list(&mut self, list: Vec<BoosterProcessGroup>) {
        let valid: HashSet<String> = list.iter().map(|g| g.process_name.clone()).collect();
        self.selected_booster_apps.retain(|n| valid.contains(n));
        if list.is_empty() {
            self.booster_state = LoadState::Empty(
                "Không có ứng dụng nền ngoài hệ thống nào chiếm trên 15 MB RAM.".to_string(),
            );
        } else {
            self.booster_state = LoadState::Ready(list);
        }
    }

    fn poll_events(&mut self, ctx: &egui::Context) {
        let now = now_epoch_ms();
        while let Ok(evt) = self.evt_rx.try_recv() {
            match evt {
                WorkerEvent::AllRefreshed {
                    hw,
                    backups,
                    booster,
                } => {
                    self.form.lock_read_only = hw.config_locked_readonly;
                    if let Some(ref cur) = hw.current_scalability {
                        self.form.custom = cur.clone();
                    }
                    self.hw_state = LoadState::Ready(hw);
                    self.apply_backups_result(backups);
                    self.apply_booster_list(booster);
                    self.ctrl.end_action();
                }
                WorkerEvent::BoosterRefreshed(list) => {
                    self.apply_booster_list(list);
                    self.ctrl.end_action();
                }
                WorkerEvent::ActionFinished {
                    ok,
                    title,
                    detail,
                    hw,
                    backups,
                    booster,
                    close_window,
                } => {
                    self.ctrl.end_action();
                    self.ctrl.show_toast(
                        if ok { ToastKind::Success } else { ToastKind::Error },
                        &title,
                        &detail,
                        now,
                    );
                    if let Some(h) = hw {
                        self.form.lock_read_only = h.config_locked_readonly;
                        self.hw_state = LoadState::Ready(h);
                    }
                    if let Some(b) = backups {
                        self.apply_backups_result(b);
                    }
                    if let Some(bs) = booster {
                        self.apply_booster_list(bs);
                    }
                    if close_window {
                        ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                    }
                }
            }
        }
        self.ctrl.dismiss_expired_toast(now);
    }

    fn handle_action(&mut self, act: ViewAction, ctx: &egui::Context) {
        let now = now_epoch_ms();
        match act {
            ViewAction::SwitchTab(tab) => {
                self.ctrl.active_tab = tab;
            }
            ViewAction::RefreshAll => {
                if self.ctrl.try_begin_action("Đang quét hệ thống...") {
                    self.hw_state = LoadState::Loading;
                    self.backups_state = LoadState::Loading;
                    self.booster_state = LoadState::Loading;
                    let _ = self.cmd_tx.send(WorkerCommand::RefreshAll {
                        backup_root: self.backup_root.clone(),
                    });
                }
            }
            ViewAction::RefreshBooster => {
                if self.ctrl.try_begin_action("Đang quét ứng dụng nền...") {
                    self.booster_state = LoadState::Loading;
                    let _ = self.cmd_tx.send(WorkerCommand::RefreshBooster);
                }
            }
            ViewAction::ApplyUserOptimizations => {
                if self.ctrl.try_begin_action("Đang tối ưu User...") {
                    let _ = self.cmd_tx.send(WorkerCommand::ApplyUser {
                        settings: self.form.effective_settings(),
                        lock_read_only: self.form.lock_read_only,
                        backup_root: self.backup_root.clone(),
                    });
                }
            }
            ViewAction::ApplyAdminOptimizations => {
                if self.ctrl.try_begin_action("Đang tối ưu Admin...") {
                    let _ = self.cmd_tx.send(WorkerCommand::ApplyAdmin {
                        include_services: self.form.admin_include_services,
                        best_power_plan: self.form.admin_best_power_plan,
                        backup_root: self.backup_root.clone(),
                    });
                }
            }
            ViewAction::CleanValorantCache => {
                if self.ctrl.try_begin_action("Đang dọn cache...") {
                    let _ = self.cmd_tx.send(WorkerCommand::CleanCache {
                        backup_root: self.backup_root.clone(),
                    });
                }
            }
            ViewAction::RelaunchAdmin => match relaunch_as_administrator() {
                Ok(()) => {
                    ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                }
                Err(e) => {
                    self.ctrl
                        .show_toast(ToastKind::Warning, "Chưa nâng quyền Admin", &e, now);
                }
            },
            ViewAction::RequestConfirm(pending) => {
                self.ctrl.open_confirm(pending);
            }
            ViewAction::LowerPrioritySelected { items } => {
                if self.ctrl.try_begin_action("Đang hạ ưu tiên CPU...") {
                    let _ = self.cmd_tx.send(WorkerCommand::LowerPriority { items });
                }
            }
            ViewAction::BoostAndLaunchValorant { items } => {
                if self.ctrl.try_begin_action("Đang mở Valorant...") {
                    let _ = self.cmd_tx.send(WorkerCommand::BoostAndLaunch { items });
                }
            }
            ViewAction::CloseAppForMatch => {
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            }
        }
    }

    fn execute_confirmed_action(&mut self, pending: PendingConfirmAction) {
        match pending {
            PendingConfirmAction::RestoreBackup { manifest_path, .. } => {
                if self.ctrl.try_begin_action("Đang khôi phục...") {
                    let _ = self.cmd_tx.send(WorkerCommand::RestoreBackup {
                        manifest_path: PathBuf::from(manifest_path),
                        backup_root: self.backup_root.clone(),
                    });
                }
            }
            PendingConfirmAction::CloseBackgroundApps { items } => {
                if self.ctrl.try_begin_action("Đang đóng ứng dụng...") {
                    let _ = self.cmd_tx.send(WorkerCommand::CloseApps { items });
                }
            }
            PendingConfirmAction::ToggleReadOnlyLock { lock } => {
                if self.ctrl.try_begin_action("Đang cập nhật Read-Only...") {
                    let _ = self.cmd_tx.send(WorkerCommand::ToggleReadOnly {
                        lock,
                        backup_root: self.backup_root.clone(),
                    });
                }
            }
        }
    }
}

impl eframe::App for ValbApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        // Apply native Windows 11 Dark Titlebar / Rounded Corners once window is visible
        if !self.dwm_applied {
            self.dwm_applied = apply_win11_dark_frame();
        }

        self.poll_events(ctx);

        let (is_admin, game_running) = match &self.hw_state {
            LoadState::Ready(hw) => (hw.is_admin, hw.valorant_running),
            _ => (false, false),
        };

        let mut pending_action: Option<ViewAction> = None;

        // Clean Windows 11 NavigationView Sidebar
        egui::SidePanel::left("valb_fluent_nav")
            .resizable(false)
            .exact_width(216.0)
            .frame(
                Frame::none()
                    .fill(BG_NAV)
                    .stroke(Stroke::new(1.0_f32, BORDER_SUBTLE))
                    .inner_margin(Margin::symmetric(SPACE_MD, SPACE_BASE)),
            )
            .show(ctx, |ui| {
                ui.add_space(SPACE_XS);
                ui.horizontal(|ui| {
                    ui.add_space(SPACE_SM);
                    if let Some(ref tex) = self.logo_texture {
                        ui.image((tex.id(), egui::vec2(28.0, 28.0)));
                        ui.add_space(SPACE_XS);
                    }
                    ui.vertical(|ui| {
                        ui.label(
                            RichText::new("VALB")
                                .size(17.0)
                                .strong()
                                .color(TEXT_PRIMARY),
                        );
                        ui.label(
                            RichText::new("Valorant Optimizer")
                                .size(FONT_CAPTION)
                                .color(TEXT_TERTIARY),
                        );
                    });
                });

                ui.add_space(SPACE_BASE);

                for tab in [
                    ActiveTab::Home,
                    ActiveTab::Optimize,
                    ActiveTab::PreMatch,
                    ActiveTab::BackupsAndGuide,
                ] {
                    if fluent_nav_item(ui, tab.glyph(), tab.title(), self.ctrl.active_tab == tab)
                        .clicked()
                    {
                        self.ctrl.active_tab = tab;
                    }
                    ui.add_space(SPACE_XS);
                }

                ui.with_layout(egui::Layout::bottom_up(egui::Align::LEFT), |ui| {
                    ui.add_space(SPACE_XS);
                    ui.horizontal(|ui| {
                        ui.add_space(SPACE_SM);
                        ui.label(
                            RichText::new("v2.0 • Rust Fluent")
                                .size(FONT_CAPTION)
                                .color(TEXT_TERTIARY),
                        );
                    });
                    ui.add_space(SPACE_XS);
                    ui.horizontal(|ui| {
                        ui.add_space(SPACE_SM);
                        let (rect, _) =
                            ui.allocate_exact_size(egui::vec2(8.0, 14.0), egui::Sense::hover());
                        ui.painter().circle_filled(
                            rect.center(),
                            3.5,
                            if is_admin { SUCCESS_DOT } else { WARNING_DOT },
                        );
                        ui.label(
                            RichText::new(if is_admin { "Administrator" } else { "Quyền User" })
                                .size(FONT_CAPTION)
                                .color(TEXT_SECONDARY),
                        );
                    });
                    if self.ctrl.is_busy {
                        ui.add_space(SPACE_SM);
                        ui.horizontal(|ui| {
                            ui.add_space(SPACE_SM);
                            ui.spinner();
                            ui.label(
                                RichText::new(
                                    self.ctrl.busy_label.as_deref().unwrap_or("Đang xử lý..."),
                                )
                                .size(FONT_CAPTION)
                                .color(TEXT_SECONDARY),
                            );
                        });
                    }
                });
            });

        // Main Fluent Canvas
        egui::CentralPanel::default()
            .frame(
                Frame::none()
                    .fill(BG_MICA)
                    .inner_margin(Margin::symmetric(SPACE_BASE + SPACE_SM, SPACE_BASE + 4.0)),
            )
            .show(ctx, |ui| {
                egui::ScrollArea::vertical()
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        let is_busy = self.ctrl.is_busy;
                        let busy_lbl = self.ctrl.busy_label.as_deref();

                        pending_action = match self.ctrl.active_tab {
                            ActiveTab::Home => render_home(ui, &self.hw_state, is_busy, busy_lbl),
                            ActiveTab::Optimize => {
                                render_optimize(ui, &self.hw_state, &mut self.form, is_busy, busy_lbl)
                            }
                            ActiveTab::PreMatch => render_prematch(
                                ui,
                                &self.booster_state,
                                &mut self.selected_booster_apps,
                                game_running,
                                is_busy,
                            ),
                            ActiveTab::BackupsAndGuide => render_backups_and_guide(
                                ui,
                                &self.backups_state,
                                &mut self.checklist,
                                is_admin,
                                game_running,
                                is_busy,
                            ),
                        };
                    });
            });

        if let Some(act) = pending_action {
            self.handle_action(act, ctx);
        }

        if let Some(pending_confirm) = self.ctrl.confirm_modal.clone() {
            if let Some(confirmed) = render_confirm_modal(ctx, &pending_confirm) {
                self.ctrl.close_confirm();
                if confirmed {
                    self.execute_confirmed_action(pending_confirm);
                }
            }
        }

        if let Some(ref toast) = self.ctrl.toast {
            if render_toast(ctx, toast) {
                self.ctrl.dismiss_toast();
            } else {
                ctx.request_repaint_after(std::time::Duration::from_millis(250));
            }
        }
    }
}
