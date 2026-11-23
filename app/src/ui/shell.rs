//! App shell: layout model (pure data), the mode switch, theme toggle, shortcuts, toasts.
use super::icons::{self, Icon};
use super::theme;
use crate::state::{
    AppState, Mode, PanelPrefs, ThemeChoice, DRAWER_MAX_H, DRAWER_MIN_H, PANEL_MAX_W, PANEL_MIN_W,
};
use egui::{Align2, Color32, Context, FontId, Key, Modifiers, Rounding, Sense, Stroke, Ui, Vec2};

/// Below this window width the side panels collapse automatically.
pub const NARROW_W: f32 = 900.0;
/// Below this window height the bottom drawer is hidden.
pub const SHORT_H: f32 = 420.0;
const TOAST_SECS: f64 = 3.0;

/// Which panels are shown and how big, for one frame. Pure data: no egui context needed.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ShellLayout {
    pub side_visible: bool,
    pub side_width: f32,
    pub drawer_visible: bool,
    pub drawer_height: f32,
}

impl ShellLayout {
    /// `window` is the screen size in points; odd values (0, NaN, huge) never panic.
    pub fn for_mode(mode: Mode, prefs: &PanelPrefs, window: Vec2) -> Self {
        let w = if window.x.is_finite() {
            window.x.max(0.0)
        } else {
            0.0
        };
        let h = if window.y.is_finite() {
            window.y.max(0.0)
        } else {
            0.0
        };
        let (open, width, drawer_open, drawer_h) = match mode {
            Mode::Build => (
                prefs.palette_open,
                prefs.palette_width,
                prefs.build_drawer_open,
                prefs.build_drawer_height,
            ),
            Mode::Program => (
                prefs.side_open,
                prefs.side_width,
                prefs.program_drawer_open,
                prefs.program_drawer_height,
            ),
        };
        let max_w = PANEL_MAX_W.min(0.4 * w).max(PANEL_MIN_W);
        let max_h = DRAWER_MAX_H.min(0.5 * h).max(DRAWER_MIN_H.min(0.5 * h));
        ShellLayout {
            side_visible: open && w >= NARROW_W,
            side_width: if width.is_finite() {
                width
            } else {
                PANEL_MIN_W
            }
            .clamp(PANEL_MIN_W, max_w),
            drawer_visible: drawer_open && h >= SHORT_H,
            drawer_height: if drawer_h.is_finite() {
                drawer_h
            } else {
                DRAWER_MIN_H
            }
            .clamp(DRAWER_MIN_H.min(max_h), max_h),
        }
    }
}

/// Border colour of a toast.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ToastTone {
    #[default]
    Info,
    Success,
    Error,
}

/// Short message shown bottom right until `until` (egui time, seconds).
#[derive(Debug, Clone, PartialEq)]
pub struct Toast {
    pub tone: ToastTone,
    pub text: String,
    pub until: f64,
}

pub fn push_toast(st: &mut AppState, ctx: &Context, text: &str) {
    push_toast_tone(st, ctx, text, ToastTone::Info);
}

pub fn push_toast_tone(st: &mut AppState, ctx: &Context, text: &str, tone: ToastTone) {
    let now = ctx.input(|i| i.time);
    st.toast = Some(Toast {
        tone,
        text: text.to_string(),
        until: now + TOAST_SECS,
    });
    ctx.request_repaint_after(std::time::Duration::from_secs_f64(TOAST_SECS + 0.05));
}

/// Draw the toast (if any) and drop it once expired.
pub fn show_toast(ctx: &Context, st: &mut AppState) {
    let now = ctx.input(|i| i.time);
    if st.toast.as_ref().is_some_and(|t| now >= t.until) {
        st.toast = None;
    }
    let Some(t) = &st.toast else { return };
    let tk = theme::tokens(ctx);
    egui::Area::new(egui::Id::new("toast"))
        .anchor(Align2::RIGHT_BOTTOM, Vec2::new(-16.0, -40.0))
        .order(egui::Order::Foreground)
        .interactable(false)
        .show(ctx, |ui| {
            egui::Frame::none()
                .fill(tk.panel_alt)
                .stroke(Stroke::new(
                    1.0,
                    match t.tone {
                        ToastTone::Info => tk.accent,
                        ToastTone::Success => tk.ok,
                        ToastTone::Error => tk.danger,
                    },
                ))
                .rounding(Rounding::same(8.0))
                .inner_margin(egui::Margin::symmetric(14.0, 10.0))
                .show(ui, |ui| {
                    ui.colored_label(tk.text, &t.text);
                });
        });
}

/// Cmd/Ctrl+1 Build, Cmd/Ctrl+2 Program.
pub fn mode_shortcut(ctx: &Context) -> Option<Mode> {
    ctx.input_mut(|i| {
        if i.consume_key(Modifiers::COMMAND, Key::Num1) {
            Some(Mode::Build)
        } else if i.consume_key(Modifiers::COMMAND, Key::Num2) {
            Some(Mode::Program)
        } else {
            None
        }
    })
}

/// Product name followed by the segmented Build | Program switch.
pub fn brand_and_mode(ui: &mut Ui, mode: &mut Mode) -> bool {
    let t = theme::tokens(ui.ctx());
    ui.label(
        egui::RichText::new("Pinboard")
            .strong()
            .size(15.0)
            .color(t.accent),
    );
    ui.add_space(4.0);
    mode_switch(ui, mode)
}

/// Pill-shaped segmented control; returns true when the selection changed.
pub fn mode_switch(ui: &mut Ui, mode: &mut Mode) -> bool {
    let t = theme::tokens(ui.ctx());
    let font = FontId::proportional(13.5);
    let seg = Vec2::new(78.0, 26.0);
    let (outer, _) =
        ui.allocate_exact_size(Vec2::new(seg.x * 2.0 + 4.0, seg.y + 4.0), Sense::hover());
    ui.painter()
        .rect(outer, 15.0, t.bg, Stroke::new(1.0, t.border));
    let mut changed = false;
    for (i, m) in Mode::ALL.into_iter().enumerate() {
        let r = egui::Rect::from_min_size(outer.min + Vec2::new(2.0 + i as f32 * seg.x, 2.0), seg);
        let resp = ui
            .interact(r, ui.id().with(("mode", i)), Sense::click())
            .on_hover_text(format!(
                "{} mode ({}+{})",
                m.label(),
                if cfg!(target_os = "macos") {
                    "Cmd"
                } else {
                    "Ctrl"
                },
                i + 1
            ));
        let sel = *mode == m;
        let (fill, fg) = if sel {
            (t.accent, t.on_accent)
        } else if resp.hovered() {
            (t.panel_alt, t.text)
        } else {
            (Color32::TRANSPARENT, t.text_dim)
        };
        ui.painter().rect_filled(r, 13.0, fill);
        ui.painter().text(
            r.center(),
            Align2::CENTER_CENTER,
            m.label(),
            font.clone(),
            fg,
        );
        if resp.clicked() && !sel {
            *mode = m;
            changed = true;
        }
    }
    changed
}

/// Flat tab strip with an accent underline under the active tab (editor tabs, drawer tabs).
pub fn tab_strip<T: Copy + PartialEq>(ui: &mut Ui, current: &mut T, tabs: &[(T, &str)]) {
    let t = theme::tokens(ui.ctx());
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 4.0;
        for &(id, label) in tabs {
            let sel = *current == id;
            let col = if sel { t.text } else { t.text_dim };
            let galley =
                ui.painter()
                    .layout_no_wrap(label.to_string(), FontId::proportional(13.5), col);
            let size = Vec2::new(galley.size().x + 20.0, 28.0);
            let (rect, resp) = ui.allocate_exact_size(size, Sense::click());
            if resp.hovered() && !sel {
                ui.painter().rect_filled(rect, 4.0, t.panel_alt);
            }
            let pos = rect.center() - galley.size() / 2.0;
            ui.painter().galley(pos, galley, col);
            if sel {
                let y = rect.bottom() - 1.0;
                ui.painter().line_segment(
                    [
                        egui::pos2(rect.left() + 4.0, y),
                        egui::pos2(rect.right() - 4.0, y),
                    ],
                    Stroke::new(2.0, t.accent),
                );
            }
            if resp.clicked() {
                *current = id;
            }
        }
    });
}

/// Sun/moon toggle; returns true when the theme changed.
pub fn theme_toggle(ui: &mut Ui, theme_choice: &mut ThemeChoice) -> bool {
    let (icon, tip) = match theme_choice {
        ThemeChoice::Dark => (Icon::Sun, "Switch to light theme"),
        ThemeChoice::Light => (Icon::Moon, "Switch to dark theme"),
    };
    if icons::flat_button(ui, icon, tip, false, true).clicked() {
        *theme_choice = theme_choice.toggled();
        return true;
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    fn win(w: f32, h: f32) -> Vec2 {
        Vec2::new(w, h)
    }

    #[test]
    fn wide_window_shows_panels() {
        let l = ShellLayout::for_mode(Mode::Build, &PanelPrefs::default(), win(1400.0, 900.0));
        assert!(l.side_visible);
        assert_eq!(l.side_width, 260.0);
        assert!(!l.drawer_visible, "build drawer is closed by default");
        let l = ShellLayout::for_mode(Mode::Program, &PanelPrefs::default(), win(1400.0, 900.0));
        assert!(l.side_visible && l.drawer_visible);
    }

    #[test]
    fn narrow_window_collapses_side_panels() {
        for mode in Mode::ALL {
            let l = ShellLayout::for_mode(mode, &PanelPrefs::default(), win(899.0, 800.0));
            assert!(!l.side_visible, "{mode:?}");
            let l = ShellLayout::for_mode(mode, &PanelPrefs::default(), win(900.0, 800.0));
            assert!(l.side_visible, "{mode:?}");
        }
    }

    #[test]
    fn closed_prefs_stay_closed_and_short_window_hides_drawer() {
        let p = PanelPrefs {
            palette_open: false,
            program_drawer_open: true,
            ..PanelPrefs::default()
        };
        assert!(!ShellLayout::for_mode(Mode::Build, &p, win(2000.0, 1000.0)).side_visible);
        assert!(ShellLayout::for_mode(Mode::Program, &p, win(2000.0, 1000.0)).drawer_visible);
        assert!(!ShellLayout::for_mode(Mode::Program, &p, win(2000.0, 300.0)).drawer_visible);
    }

    #[test]
    fn odd_sizes_never_panic_and_stay_in_range() {
        let weird = [0.0, -5.0, 1.0, 1e9, f32::NAN, f32::INFINITY];
        let prefs = [
            PanelPrefs::default(),
            PanelPrefs {
                palette_width: f32::NAN,
                side_width: -1.0,
                build_drawer_height: 1e12,
                program_drawer_height: f32::INFINITY,
                ..PanelPrefs::default()
            },
        ];
        for p in &prefs {
            for &w in &weird {
                for &h in &weird {
                    for mode in Mode::ALL {
                        let l = ShellLayout::for_mode(mode, p, win(w, h));
                        assert!(l.side_width.is_finite() && l.side_width >= PANEL_MIN_W);
                        assert!(l.drawer_height.is_finite() && l.drawer_height >= 0.0);
                        assert!(l.drawer_height <= DRAWER_MAX_H);
                    }
                }
            }
        }
    }

    #[test]
    fn side_width_limited_to_40_percent_of_window() {
        let p = PanelPrefs {
            palette_width: 500.0,
            ..PanelPrefs::default()
        };
        let l = ShellLayout::for_mode(Mode::Build, &p, win(1000.0, 800.0));
        assert_eq!(l.side_width, 400.0);
    }

    #[test]
    fn mode_shortcut_maps_keys() {
        let ctx = Context::default();
        let mut raw = egui::RawInput::default();
        raw.events.push(egui::Event::Key {
            key: Key::Num2,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: Modifiers::COMMAND,
        });
        ctx.begin_pass(raw);
        assert_eq!(mode_shortcut(&ctx), Some(Mode::Program));
        assert_eq!(mode_shortcut(&ctx), None, "consumed");
        let _ = ctx.end_pass();
    }
}
