#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ActiveTab {
    Home,
    Optimize,
    PreMatch,
    BackupsAndGuide,
}

impl ActiveTab {
    pub fn title(self) -> &'static str {
        match self {
            ActiveTab::Home => "Trang chủ",
            ActiveTab::Optimize => "Tối ưu hóa",
            ActiveTab::PreMatch => "Trước trận",
            ActiveTab::BackupsAndGuide => "Sao lưu & Hướng dẫn",
        }
    }

    pub fn glyph(self) -> &'static str {
        match self {
            // Standard Segoe MDL2 Assets / clean Unicode symbols with Segoe UI fallback
            ActiveTab::Home => "⌂",
            ActiveTab::Optimize => "⚡",
            ActiveTab::PreMatch => "▶",
            ActiveTab::BackupsAndGuide => "↺",
        }
    }
}

/// Complete 4-state UI representation per `ui-ux-pro-architect`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LoadState<T> {
    Loading,
    Empty(String),
    Error(String),
    Ready(T),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ToastKind {
    Success,
    Warning,
    Error,
    Info,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ToastMessage {
    pub kind: ToastKind,
    pub title: String,
    pub detail: String,
    pub created_epoch_ms: u64,
    pub duration_ms: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PendingConfirmAction {
    RestoreBackup {
        manifest_path: String,
        label: String,
    },
    CloseBackgroundApps {
        items: Vec<(String, Vec<u32>)>,
    },
    ToggleReadOnlyLock {
        lock: bool,
    },
}

#[derive(Debug, Clone)]
pub struct UiController {
    pub active_tab: ActiveTab,
    pub is_busy: bool,
    pub busy_label: Option<String>,
    pub toast: Option<ToastMessage>,
    pub confirm_modal: Option<PendingConfirmAction>,
}

impl Default for UiController {
    fn default() -> Self {
        Self {
            active_tab: ActiveTab::Home,
            is_busy: false,
            busy_label: None,
            toast: None,
            confirm_modal: None,
        }
    }
}

impl UiController {
    /// Anti double-submit lock: returns `false` if another async action is already in flight.
    pub fn try_begin_action(&mut self, label: &str) -> bool {
        if self.is_busy {
            return false;
        }
        self.is_busy = true;
        self.busy_label = Some(label.to_string());
        true
    }

    pub fn end_action(&mut self) {
        self.is_busy = false;
        self.busy_label = None;
    }

    pub fn show_toast(&mut self, kind: ToastKind, title: &str, detail: &str, now_ms: u64) {
        self.toast = Some(ToastMessage {
            kind,
            title: title.to_string(),
            detail: detail.to_string(),
            created_epoch_ms: now_ms,
            duration_ms: 4_500,
        });
    }

    pub fn dismiss_toast(&mut self) {
        self.toast = None;
    }

    pub fn dismiss_expired_toast(&mut self, now_ms: u64) {
        if let Some(ref t) = self.toast {
            if now_ms.saturating_sub(t.created_epoch_ms) >= t.duration_ms {
                self.toast = None;
            }
        }
    }

    pub fn open_confirm(&mut self, action: PendingConfirmAction) {
        self.confirm_modal = Some(action);
    }

    pub fn close_confirm(&mut self) {
        self.confirm_modal = None;
    }
}
