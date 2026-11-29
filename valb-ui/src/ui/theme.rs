use egui::{
    pos2, vec2, Align, Align2, Color32, Context, FontData, FontDefinitions, FontFamily, FontId,
    Frame, Margin, Pos2, Rect, Response, RichText, Rounding, Sense, Shape, Stroke, Ui, Vec2,
};
use std::f32::consts::TAU;
use std::fs;
use std::path::Path;

// ============================================================================
// Windows 11 Fluent Design 2 Tokens (4px/8px Grid + WCAG AA/AAA Contrast)
// ============================================================================
pub const SPACE_XS: f32 = 4.0;
pub const SPACE_SM: f32 = 8.0;
pub const SPACE_MD: f32 = 12.0;
pub const SPACE_BASE: f32 = 16.0;
pub const SPACE_LG: f32 = 24.0;

pub const FONT_TITLE: f32 = 24.0;
pub const FONT_SUBTITLE: f32 = 17.0;
pub const FONT_SECTION: f32 = 14.5;
pub const FONT_BODY: f32 = 13.5;
pub const FONT_CAPTION: f32 = 12.0;

// Neutral Windows 11 Dark Mode Layers
pub const BG_MICA: Color32 = Color32::from_rgb(32, 32, 32); // #202020
pub const BG_NAV: Color32 = Color32::from_rgb(28, 28, 28); // #1C1C1C
pub const BG_CARD: Color32 = Color32::from_rgb(43, 43, 43); // #2B2B2B
pub const BG_CARD_ALT: Color32 = Color32::from_rgb(50, 50, 50); // #323232
pub const BG_CONTROL: Color32 = Color32::from_rgb(55, 55, 55); // #373737
pub const BG_CONTROL_HOVER: Color32 = Color32::from_rgb(64, 64, 64); // #404040

pub const BORDER_SUBTLE: Color32 = Color32::from_rgb(56, 56, 56); // #383838
pub const BORDER_CONTROL: Color32 = Color32::from_rgb(72, 72, 72); // #484848

pub const TEXT_PRIMARY: Color32 = Color32::from_rgb(255, 255, 255);
pub const TEXT_SECONDARY: Color32 = Color32::from_rgb(198, 198, 198); // ~9.0:1 on BG_CARD
pub const TEXT_TERTIARY: Color32 = Color32::from_rgb(154, 154, 154); // ~5.3:1 on BG_CARD

// Signature Windows 11 Dark Mode Accent Blue
pub const ACCENT: Color32 = Color32::from_rgb(96, 205, 255); // #60CDFF
pub const ACCENT_HOVER: Color32 = Color32::from_rgb(122, 214, 255);
pub const ACCENT_ON_FILL: Color32 = Color32::from_rgb(0, 26, 41); // >11:1 WCAG AAA contrast

// Semantic Fluent Status Colors
pub const SUCCESS_DOT: Color32 = Color32::from_rgb(108, 203, 95); // #6CCB5F
pub const SUCCESS_BG: Color32 = Color32::from_rgb(33, 52, 34);
pub const SUCCESS_BORDER: Color32 = Color32::from_rgb(57, 94, 58);

pub const WARNING_DOT: Color32 = Color32::from_rgb(252, 225, 0); // #FCE100
pub const WARNING_BG: Color32 = Color32::from_rgb(58, 51, 28);
pub const WARNING_BORDER: Color32 = Color32::from_rgb(112, 97, 42);

pub const DANGER_DOT: Color32 = Color32::from_rgb(255, 153, 164); // #FF99A4
pub const DANGER_BG: Color32 = Color32::from_rgb(63, 35, 39);
pub const DANGER_BORDER: Color32 = Color32::from_rgb(126, 62, 70);

pub const INFO_BG: Color32 = Color32::from_rgb(30, 48, 64);
pub const INFO_BORDER: Color32 = Color32::from_rgb(54, 96, 130);

/// Loads Windows Segoe UI Variable (Win11) or Segoe UI (Win10) + Consolas for crisp Vietnamese text.
pub fn configure_fluent_fonts(ctx: &Context) -> bool {
    let mut fonts = FontDefinitions::default();
    let mut loaded_vn = false;

    let candidates = [
        r"C:\Windows\Fonts\SegUIVar.ttf",
        r"C:\Windows\Fonts\segoeui.ttf",
        r"C:\Windows\Fonts\arial.ttf",
    ];
    for font_path in candidates {
        if Path::new(font_path).exists() {
            if let Ok(bytes) = fs::read(font_path) {
                fonts
                    .font_data
                    .insert("fluent_sans".to_owned(), FontData::from_owned(bytes));
                fonts
                    .families
                    .entry(FontFamily::Proportional)
                    .or_default()
                    .insert(0, "fluent_sans".to_owned());
                loaded_vn = true;
                break;
            }
        }
    }

    let mono_path = r"C:\Windows\Fonts\consola.ttf";
    if Path::new(mono_path).exists() {
        if let Ok(bytes) = fs::read(mono_path) {
            fonts
                .font_data
                .insert("fluent_mono".to_owned(), FontData::from_owned(bytes));
            fonts
                .families
                .entry(FontFamily::Monospace)
                .or_default()
                .insert(0, "fluent_mono".to_owned());
        }
    }

    ctx.set_fonts(fonts);
    loaded_vn
}

/// Applies the calm Windows 11 Fluent 2 Dark theme globally.
pub fn apply_fluent_theme(ctx: &Context) {
    let mut style = (*ctx.style()).clone();
    style.spacing.item_spacing = Vec2::new(SPACE_SM, SPACE_SM);
    style.spacing.button_padding = Vec2::new(SPACE_MD, SPACE_SM);
    style.spacing.window_margin = Margin::same(SPACE_BASE);
    style.spacing.interact_size = Vec2::new(36.0, 32.0);
    style.spacing.scroll.bar_width = 6.0;

    let mut visuals = egui::Visuals::dark();
    visuals.panel_fill = BG_MICA;
    visuals.window_fill = BG_CARD;
    visuals.extreme_bg_color = BG_NAV;
    visuals.faint_bg_color = BG_CARD_ALT;
    visuals.override_text_color = Some(TEXT_PRIMARY);
    visuals.window_rounding = Rounding::same(8.0);
    visuals.window_stroke = Stroke::new(1.0_f32, BORDER_SUBTLE);

    visuals.widgets.noninteractive.bg_fill = BG_CARD;
    visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0_f32, BORDER_SUBTLE);
    visuals.widgets.noninteractive.fg_stroke = Stroke::new(1.0_f32, TEXT_PRIMARY);
    visuals.widgets.noninteractive.rounding = Rounding::same(4.0);

    visuals.widgets.inactive.bg_fill = BG_CONTROL;
    visuals.widgets.inactive.bg_stroke = Stroke::new(1.0_f32, BORDER_CONTROL);
    visuals.widgets.inactive.fg_stroke = Stroke::new(1.0_f32, TEXT_PRIMARY);
    visuals.widgets.inactive.rounding = Rounding::same(4.0);

    visuals.widgets.hovered.bg_fill = BG_CONTROL_HOVER;
    visuals.widgets.hovered.bg_stroke = Stroke::new(1.0_f32, Color32::from_rgb(96, 96, 96));
    visuals.widgets.hovered.fg_stroke = Stroke::new(1.0_f32, Color32::WHITE);
    visuals.widgets.hovered.rounding = Rounding::same(4.0);

    visuals.widgets.active.bg_fill = Color32::from_rgb(46, 46, 46);
    visuals.widgets.active.bg_stroke = Stroke::new(1.0_f32, ACCENT);
    visuals.widgets.active.fg_stroke = Stroke::new(1.0_f32, Color32::WHITE);
    visuals.widgets.active.rounding = Rounding::same(4.0);

    visuals.selection.bg_fill = Color32::from_rgba_unmultiplied(96, 205, 255, 65);
    visuals.selection.stroke = Stroke::new(1.5_f32, ACCENT);

    style.visuals = visuals;
    ctx.set_style(style);
}

/// Windows 11 NavigationView sidebar item with iconic 3px left Accent indicator pill.
pub fn fluent_nav_item(ui: &mut Ui, glyph: &str, label: &str, selected: bool) -> Response {
    let width = ui.available_width();
    let (rect, resp) = ui.allocate_exact_size(vec2(width, 38.0), Sense::click());

    let fill = if selected {
        Color32::from_rgb(45, 45, 45)
    } else if resp.hovered() {
        Color32::from_rgb(38, 38, 38)
    } else {
        Color32::TRANSPARENT
    };

    ui.painter().rect_filled(rect, Rounding::same(5.0), fill);

    if selected {
        let pill = Rect::from_min_size(
            pos2(rect.left() + 2.0, rect.center().y - 8.0),
            vec2(3.0, 16.0),
        );
        ui.painter().rect_filled(pill, Rounding::same(1.5), ACCENT);
    }

    let glyph_color = if selected { ACCENT } else { TEXT_SECONDARY };
    let text_color = if selected { TEXT_PRIMARY } else { TEXT_SECONDARY };

    ui.painter().text(
        pos2(rect.left() + 16.0, rect.center().y),
        Align2::LEFT_CENTER,
        glyph,
        FontId::proportional(14.5),
        glyph_color,
    );
    ui.painter().text(
        pos2(rect.left() + 40.0, rect.center().y),
        Align2::LEFT_CENTER,
        label,
        FontId::proportional(FONT_BODY),
        text_color,
    );

    resp
}

/// Clean Windows 11 Settings Card surface (`#2B2B2B`, `6px` radius, `1px` subtle border).
pub fn fluent_card(ui: &mut Ui, add_contents: impl FnOnce(&mut Ui)) {
    Frame::none()
        .fill(BG_CARD)
        .stroke(Stroke::new(1.0_f32, BORDER_SUBTLE))
        .rounding(Rounding::same(6.0))
        .inner_margin(Margin::symmetric(SPACE_BASE, SPACE_MD + 2.0))
        .show(ui, add_contents);
}

/// Standard Windows 11 Settings Row (Title + muted subtitle on left, interactive control on right).
pub fn fluent_settings_row(
    ui: &mut Ui,
    title: &str,
    subtitle: &str,
    right_widget: impl FnOnce(&mut Ui),
) {
    fluent_card(ui, |ui| {
        ui.horizontal(|ui| {
            ui.vertical(|ui| {
                ui.label(RichText::new(title).size(FONT_BODY).strong().color(TEXT_PRIMARY));
                ui.label(RichText::new(subtitle).size(FONT_CAPTION).color(TEXT_TERTIARY));
            });
            ui.with_layout(egui::Layout::right_to_left(Align::Center), right_widget);
        });
    });
}

/// Native-style animated Windows 11 ToggleSwitch (`40x20px`).
pub fn fluent_toggle(ui: &mut Ui, on: &mut bool, enabled: bool) -> Response {
    let desired_size = vec2(40.0, 20.0);
    let sense = if enabled { Sense::click() } else { Sense::hover() };
    let (rect, mut response) = ui.allocate_exact_size(desired_size, sense);

    if enabled && response.clicked() {
        *on = !*on;
        response.mark_changed();
    }

    let how_on = ui.ctx().animate_bool(response.id, *on);
    let radius = rect.height() * 0.5;

    let (track_fill, track_stroke, knob_color) = if *on {
        let fill = if !enabled {
            Color32::from_rgb(66, 98, 114)
        } else if response.hovered() {
            ACCENT_HOVER
        } else {
            ACCENT
        };
        (fill, Stroke::NONE, ACCENT_ON_FILL)
    } else {
        let fill = if response.hovered() && enabled {
            Color32::from_rgb(56, 56, 56)
        } else {
            Color32::TRANSPARENT
        };
        let border = if enabled { TEXT_TERTIARY } else { BORDER_CONTROL };
        (fill, Stroke::new(1.2_f32, border), TEXT_SECONDARY)
    };

    ui.painter()
        .rect(rect, Rounding::same(radius), track_fill, track_stroke);

    let knob_x = egui::lerp((rect.left() + radius)..=(rect.right() - radius), how_on);
    let knob_r = if response.hovered() && enabled { 6.5 } else { 6.0 };
    ui.painter()
        .circle_filled(pos2(knob_x, rect.center().y), knob_r, knob_color);

    response
}

/// Compact Fluent Status Indicator (8px colored dot + crisp label, zero boxy clutter).
pub fn fluent_status_dot(ui: &mut Ui, ok: bool, ok_label: &str, off_label: &str) {
    ui.horizontal(|ui| {
        let (rect, _) = ui.allocate_exact_size(vec2(10.0, 14.0), Sense::hover());
        let color = if ok { SUCCESS_DOT } else { TEXT_TERTIARY };
        ui.painter()
            .circle_filled(rect.center(), 4.0, color);
        ui.label(
            RichText::new(if ok { ok_label } else { off_label })
                .size(FONT_CAPTION)
                .color(if ok { SUCCESS_DOT } else { TEXT_TERTIARY }),
        );
    });
}

/// Subtle Fluent status pill for header chips (non-shouting, native Win11 look).
pub fn fluent_pill(ui: &mut Ui, text: &str, dot_color: Color32) {
    Frame::none()
        .fill(BG_CARD)
        .stroke(Stroke::new(1.0_f32, BORDER_SUBTLE))
        .rounding(Rounding::same(12.0))
        .inner_margin(Margin::symmetric(SPACE_MD - 2.0, SPACE_XS))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                let (rect, _) = ui.allocate_exact_size(vec2(8.0, 12.0), Sense::hover());
                ui.painter().circle_filled(rect.center(), 3.5, dot_color);
                ui.label(RichText::new(text).size(FONT_CAPTION).color(TEXT_SECONDARY));
            });
        });
}

/// Windows 11 Primary Accent Button (`#60CDFF` fill with crisp dark text — signature Win11 style).
pub fn fluent_primary_button(ui: &mut Ui, label: &str, enabled: bool) -> Response {
    let fill = if enabled {
        ACCENT
    } else {
        Color32::from_rgb(66, 86, 98)
    };
    let fg = if enabled {
        ACCENT_ON_FILL
    } else {
        TEXT_TERTIARY
    };
    let btn = egui::Button::new(RichText::new(label).size(FONT_BODY).strong().color(fg))
        .fill(fill)
        .stroke(Stroke::NONE)
        .rounding(Rounding::same(5.0))
        .min_size(Vec2::new(124.0, 34.0));
    ui.add_enabled(enabled, btn)
}

/// Standard Fluent Secondary Button.
pub fn fluent_secondary_button(ui: &mut Ui, label: &str, enabled: bool) -> Response {
    let btn = egui::Button::new(
        RichText::new(label)
            .size(FONT_BODY)
            .color(if enabled { TEXT_PRIMARY } else { TEXT_TERTIARY }),
    )
    .fill(BG_CONTROL)
    .stroke(Stroke::new(1.0_f32, BORDER_CONTROL))
    .rounding(Rounding::same(5.0))
    .min_size(Vec2::new(96.0, 34.0));
    ui.add_enabled(enabled, btn)
}

/// Subtle Fluent Destructive Button.
pub fn fluent_danger_button(ui: &mut Ui, label: &str, enabled: bool) -> Response {
    let btn = egui::Button::new(
        RichText::new(label)
            .size(FONT_BODY)
            .color(if enabled { DANGER_DOT } else { TEXT_TERTIARY }),
    )
    .fill(DANGER_BG)
    .stroke(Stroke::new(1.0_f32, DANGER_BORDER))
    .rounding(Rounding::same(5.0))
    .min_size(Vec2::new(104.0, 34.0));
    ui.add_enabled(enabled, btn)
}

/// Sleek Windows 11 Segmented Control.
pub fn fluent_segmented<T: Copy + PartialEq>(
    ui: &mut Ui,
    current: &mut T,
    options: &[(T, &str)],
) -> bool {
    let mut changed = false;
    Frame::none()
        .fill(BG_NAV)
        .stroke(Stroke::new(1.0_f32, BORDER_SUBTLE))
        .rounding(Rounding::same(6.0))
        .inner_margin(Margin::same(3.0))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 3.0;
                for &(val, lbl) in options {
                    let selected = *current == val;
                    let btn = egui::Button::new(
                        RichText::new(lbl)
                            .size(FONT_CAPTION)
                            .strong()
                            .color(if selected { ACCENT_ON_FILL } else { TEXT_SECONDARY }),
                    )
                    .fill(if selected { ACCENT } else { Color32::TRANSPARENT })
                    .stroke(Stroke::NONE)
                    .rounding(Rounding::same(4.0))
                    .min_size(Vec2::new(92.0, 28.0));
                    if ui.add(btn).clicked() && !selected {
                        *current = val;
                        changed = true;
                    }
                }
            });
        });
    changed
}

/// Collapsible Windows 11 Settings Expander Card.
pub fn fluent_expander(
    ui: &mut Ui,
    id_salt: &str,
    title: &str,
    subtitle: &str,
    default_open: bool,
    add_body: impl FnOnce(&mut Ui),
) {
    let id = ui.make_persistent_id(id_salt);
    let mut open = ui.data_mut(|d| d.get_temp::<bool>(id).unwrap_or(default_open));

    fluent_card(ui, |ui| {
        let header_resp = ui
            .horizontal(|ui| {
                ui.vertical(|ui| {
                    ui.label(RichText::new(title).size(FONT_BODY).strong().color(TEXT_PRIMARY));
                    ui.label(RichText::new(subtitle).size(FONT_CAPTION).color(TEXT_TERTIARY));
                });
                ui.with_layout(egui::Layout::right_to_left(Align::Center), |ui| {
                    let chevron = if open { "▾" } else { "▸" };
                    if ui
                        .add(
                            egui::Button::new(RichText::new(chevron).size(15.0).color(TEXT_SECONDARY))
                                .fill(Color32::TRANSPARENT)
                                .stroke(Stroke::NONE)
                                .min_size(Vec2::new(28.0, 28.0)),
                        )
                        .clicked()
                    {
                        open = !open;
                    }
                });
            })
            .response;

        if header_resp.interact(Sense::click()).clicked() {
            open = !open;
        }

        if open {
            ui.add_space(SPACE_SM);
            ui.separator();
            ui.add_space(SPACE_SM);
            add_body(ui);
        }
    });

    ui.data_mut(|d| d.insert_temp(id, open));
}

/// Smooth anti-aliased Windows 11 circular progress ring for FPS Readiness Score.
pub fn fluent_score_ring(ui: &mut Ui, score: u8) {
    let size = 84.0;
    let (rect, _) = ui.allocate_exact_size(vec2(size, size), Sense::hover());
    let center = rect.center();
    let radius = 34.0;
    let stroke_w = 6.0_f32;

    // Background track ring
    ui.painter()
        .circle_stroke(center, radius, Stroke::new(stroke_w, BORDER_CONTROL));

    // Active progress arc
    let frac = (score.min(100) as f32) / 100.0;
    let segments = 48usize;
    let active_segs = ((segments as f32) * frac).round() as usize;
    if active_segs > 0 {
        let mut pts: Vec<Pos2> = Vec::with_capacity(active_segs + 1);
        let start_angle = -TAU / 4.0; // 12 o'clock
        for i in 0..=active_segs {
            let angle = start_angle + (i as f32 / segments as f32) * TAU;
            pts.push(pos2(
                center.x + radius * angle.cos(),
                center.y + radius * angle.sin(),
            ));
        }
        let arc_color = if score >= 90 {
            SUCCESS_DOT
        } else if score >= 60 {
            ACCENT
        } else {
            WARNING_DOT
        };
        ui.painter()
            .add(Shape::line(pts, Stroke::new(stroke_w, arc_color)));
    }

    // Score text centered
    ui.painter().text(
        pos2(center.x, center.y - 4.0),
        Align2::CENTER_CENTER,
        format!("{score}"),
        FontId::proportional(22.0),
        TEXT_PRIMARY,
    );
    ui.painter().text(
        pos2(center.x, center.y + 14.0),
        Align2::CENTER_CENTER,
        "/ 100",
        FontId::proportional(11.0),
        TEXT_TERTIARY,
    );
}

/// Fixed-height Loading Skeleton card (zero CLS).
pub fn skeleton_card(ui: &mut Ui, height: f32, caption: &str) {
    let t = ui.input(|i| i.time);
    let pulse = ((t * 3.0).sin() * 0.5 + 0.5) as f32;
    let v = (52.0 + pulse * 14.0) as u8;
    let bar_color = Color32::from_rgb(v, v, v);

    fluent_card(ui, |ui| {
        ui.set_min_height(height);
        ui.vertical(|ui| {
            ui.horizontal(|ui| {
                ui.spinner();
                ui.label(RichText::new(caption).size(FONT_BODY).color(TEXT_SECONDARY));
            });
            ui.add_space(SPACE_MD);
            for frac in [0.62_f32, 0.88, 0.44] {
                let avail = (ui.available_width() * frac).max(80.0);
                let (rect, _) = ui.allocate_exact_size(vec2(avail, 10.0), Sense::hover());
                ui.painter().rect_filled(rect, Rounding::same(4.0), bar_color);
                ui.add_space(SPACE_SM);
            }
        });
    });
    ui.ctx()
        .request_repaint_after(std::time::Duration::from_millis(60));
}

/// Complete 3-part Fluent Empty State (dot indicator + clear message + CTA).
pub fn empty_state_panel(
    ui: &mut Ui,
    title: &str,
    description: &str,
    cta_label: &str,
) -> bool {
    let mut clicked = false;
    fluent_card(ui, |ui| {
        ui.set_min_height(148.0);
        ui.vertical_centered(|ui| {
            ui.add_space(SPACE_MD);
            ui.label(RichText::new(title).size(FONT_SUBTITLE).strong().color(TEXT_PRIMARY));
            ui.add_space(SPACE_XS);
            ui.label(RichText::new(description).size(FONT_BODY).color(TEXT_TERTIARY));
            ui.add_space(SPACE_BASE);
            if fluent_primary_button(ui, cta_label, true).clicked() {
                clicked = true;
            }
            ui.add_space(SPACE_MD);
        });
    });
    clicked
}

/// User-friendly Fluent Error State with Retry action.
pub fn error_state_panel(
    ui: &mut Ui,
    title: &str,
    friendly_message: &str,
    retry_label: &str,
) -> bool {
    let mut retry = false;
    Frame::none()
        .fill(DANGER_BG)
        .stroke(Stroke::new(1.0_f32, DANGER_BORDER))
        .rounding(Rounding::same(6.0))
        .inner_margin(Margin::same(SPACE_BASE))
        .show(ui, |ui| {
            ui.vertical(|ui| {
                ui.label(RichText::new(title).size(FONT_SECTION).strong().color(DANGER_DOT));
                ui.add_space(SPACE_XS);
                ui.label(RichText::new(friendly_message).size(FONT_BODY).color(TEXT_PRIMARY));
                ui.add_space(SPACE_MD);
                if fluent_secondary_button(ui, retry_label, true).clicked() {
                    retry = true;
                }
            });
        });
    retry
}
