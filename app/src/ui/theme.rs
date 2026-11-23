//! Design system: colour tokens for the dark and light theme and `apply`, which turns them
//! into egui visuals, spacing, text styles and widget styles. Fonts: egui's bundled defaults
//! (no font embedded, to keep the binary small and the licences simple).
use crate::state::ThemeChoice;
use egui::{
    Color32, Context, FontFamily, FontId, Id, Margin, Rounding, Stroke, TextStyle, Vec2, Visuals,
};

/// Every colour the UI uses. Dark is modelled on the Arduino IDE 2 look; light is its twin.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Tokens {
    pub dark: bool,
    /// Window / canvas background.
    pub bg: Color32,
    /// Side panels, toolbar, status bar.
    pub panel: Color32,
    /// Raised or hovered surfaces (rail, tab strip, inputs).
    pub panel_alt: Color32,
    pub border: Color32,
    pub text: Color32,
    pub text_dim: Color32,
    /// Primary buttons, active tab underline, links.
    pub accent: Color32,
    pub accent_hover: Color32,
    /// Text/icons drawn on `accent`.
    pub on_accent: Color32,
    pub danger: Color32,
    pub warn: Color32,
    pub ok: Color32,
    pub editor_bg: Color32,
    pub line_number: Color32,
}

const fn rgb(hex: u32) -> Color32 {
    Color32::from_rgb((hex >> 16) as u8, (hex >> 8) as u8, hex as u8)
}

impl Tokens {
    pub fn dark() -> Self {
        Tokens {
            dark: true,
            bg: rgb(0x1B1F23),
            panel: rgb(0x242A2E),
            panel_alt: rgb(0x2D353A),
            border: rgb(0x3B454B),
            text: rgb(0xDAE3E3),
            text_dim: rgb(0x9FADAF),
            accent: rgb(0x00B5B8),
            accent_hover: rgb(0x2CCFD2),
            on_accent: rgb(0x0B1416),
            danger: rgb(0xFF8A80),
            warn: rgb(0xF2B84B),
            ok: rgb(0x6FD99A),
            editor_bg: rgb(0x1E2327),
            line_number: rgb(0x9AA8AA),
        }
    }

    pub fn light() -> Self {
        Tokens {
            dark: false,
            bg: rgb(0xFFFFFF),
            panel: rgb(0xF2F5F6),
            panel_alt: rgb(0xE4EAEB),
            border: rgb(0xC3CFD1),
            text: rgb(0x1F2A2C),
            text_dim: rgb(0x4F5D60),
            accent: rgb(0x00717A),
            accent_hover: rgb(0x005459),
            on_accent: rgb(0xFFFFFF),
            danger: rgb(0xB3261E),
            warn: rgb(0x7A4F00),
            ok: rgb(0x1B6E3A),
            editor_bg: rgb(0xFFFFFF),
            line_number: rgb(0x596769),
        }
    }

    pub fn for_choice(c: ThemeChoice) -> Self {
        match c {
            ThemeChoice::Dark => Self::dark(),
            ThemeChoice::Light => Self::light(),
        }
    }
}

/// Tokens last applied to `ctx` (dark default before the first `apply`).
pub fn tokens(ctx: &Context) -> Tokens {
    ctx.data(|d| d.get_temp::<Tokens>(Id::NULL))
        .unwrap_or_else(Tokens::dark)
}

#[cfg(test)]
fn lin(c: u8) -> f64 {
    let v = f64::from(c) / 255.0;
    if v <= 0.03928 {
        v / 12.92
    } else {
        ((v + 0.055) / 1.055).powf(2.4)
    }
}

#[cfg(test)]
fn luminance(c: Color32) -> f64 {
    0.2126 * lin(c.r()) + 0.7152 * lin(c.g()) + 0.0722 * lin(c.b())
}

/// WCAG 2.x contrast ratio, 1.0 ..= 21.0.
#[cfg(test)]
pub fn contrast(a: Color32, b: Color32) -> f64 {
    let (la, lb) = (luminance(a), luminance(b));
    let (hi, lo) = if la > lb { (la, lb) } else { (lb, la) };
    (hi + 0.05) / (lo + 0.05)
}

/// Layout constants shared by the shell (logical points).
pub const RAIL_W: f32 = 48.0;
pub const TOOLBAR_H: f32 = 44.0;
pub const STATUS_H: f32 = 24.0;
pub const ROUND_BTN: f32 = 30.0;

pub fn apply(ctx: &Context, t: &Tokens) {
    ctx.data_mut(|d| d.insert_temp(Id::NULL, *t));
    let mut v = if t.dark {
        Visuals::dark()
    } else {
        Visuals::light()
    };
    v.dark_mode = t.dark;
    v.panel_fill = t.bg;
    v.window_fill = t.panel;
    v.window_stroke = Stroke::new(1.0, t.border);
    v.extreme_bg_color = t.editor_bg;
    v.faint_bg_color = t.panel_alt;
    v.code_bg_color = t.panel_alt;
    v.hyperlink_color = t.accent;
    v.warn_fg_color = t.warn;
    v.error_fg_color = t.danger;
    v.selection.bg_fill = t.accent.gamma_multiply(if t.dark { 0.35 } else { 0.25 });
    v.selection.stroke = Stroke::new(1.0, t.accent);
    v.window_rounding = Rounding::same(8.0);
    v.menu_rounding = Rounding::same(6.0);
    v.popup_shadow.color = Color32::from_black_alpha(if t.dark { 120 } else { 40 });
    v.window_shadow.color = v.popup_shadow.color;
    let r = Rounding::same(6.0);
    let w = &mut v.widgets;
    w.noninteractive.bg_fill = t.panel;
    w.noninteractive.weak_bg_fill = t.panel;
    w.noninteractive.bg_stroke = Stroke::new(1.0, t.border);
    w.noninteractive.fg_stroke = Stroke::new(1.0, t.text);
    w.inactive.bg_fill = t.panel_alt;
    w.inactive.weak_bg_fill = t.panel_alt;
    w.inactive.bg_stroke = Stroke::new(1.0, t.border);
    w.inactive.fg_stroke = Stroke::new(1.0, t.text);
    w.hovered.bg_fill = t.border;
    w.hovered.weak_bg_fill = t.border;
    w.hovered.bg_stroke = Stroke::new(1.0, t.accent);
    w.hovered.fg_stroke = Stroke::new(1.5, t.text);
    w.active.bg_fill = t.accent;
    w.active.weak_bg_fill = t.accent;
    w.active.bg_stroke = Stroke::new(1.0, t.accent_hover);
    w.active.fg_stroke = Stroke::new(1.5, t.on_accent);
    w.open.bg_fill = t.panel_alt;
    w.open.weak_bg_fill = t.panel_alt;
    w.open.bg_stroke = Stroke::new(1.0, t.border);
    w.open.fg_stroke = Stroke::new(1.0, t.text);
    for s in [
        &mut w.noninteractive,
        &mut w.inactive,
        &mut w.hovered,
        &mut w.active,
        &mut w.open,
    ] {
        s.rounding = r;
    }
    // Scrollbars: slim, floating, accent on hover.
    v.striped = false;

    let mut style = (*ctx.style()).clone();
    style.visuals = v;
    style.spacing.item_spacing = Vec2::new(8.0, 6.0);
    style.spacing.button_padding = Vec2::new(10.0, 4.0);
    style.spacing.interact_size = Vec2::new(32.0, 24.0);
    style.spacing.menu_margin = Margin::same(6.0);
    style.spacing.window_margin = Margin::same(10.0);
    style.spacing.scroll.bar_width = 8.0;
    style.spacing.scroll.floating = true;
    style.spacing.scroll.foreground_color = false;
    let fam = FontFamily::Proportional;
    style.text_styles = [
        (TextStyle::Small, FontId::new(11.0, fam.clone())),
        (TextStyle::Body, FontId::new(13.5, fam.clone())),
        (TextStyle::Button, FontId::new(13.5, fam.clone())),
        (TextStyle::Heading, FontId::new(16.0, fam)),
        (
            TextStyle::Monospace,
            FontId::new(13.0, FontFamily::Monospace),
        ),
    ]
    .into();
    ctx.set_style(style);
}

/// Frame for toolbars, side panels and the status bar.
pub fn panel_frame(t: &Tokens) -> egui::Frame {
    egui::Frame::none()
        .fill(t.panel)
        .stroke(Stroke::new(1.0, t.border))
        .inner_margin(Margin::symmetric(8.0, 4.0))
}

/// Frame for the central area.
pub fn central_frame(t: &Tokens) -> egui::Frame {
    egui::Frame::none().fill(t.bg)
}

/// Rounded teal primary button with a text label.
pub fn primary_button(ui: &mut egui::Ui, label: &str) -> egui::Response {
    let t = tokens(ui.ctx());
    ui.add(
        egui::Button::new(egui::RichText::new(label).color(t.on_accent).strong())
            .fill(t.accent)
            .stroke(Stroke::NONE)
            .rounding(Rounding::same(14.0))
            .min_size(Vec2::new(0.0, 26.0)),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn contrast_reference_values() {
        assert!((contrast(Color32::BLACK, Color32::WHITE) - 21.0).abs() < 0.01);
        assert!((contrast(Color32::WHITE, Color32::WHITE) - 1.0).abs() < 1e-9);
    }

    #[test]
    fn text_pairs_meet_wcag_aa_in_both_themes() {
        for t in [Tokens::dark(), Tokens::light()] {
            let name = if t.dark { "dark" } else { "light" };
            let surfaces = [
                ("bg", t.bg),
                ("panel", t.panel),
                ("panel_alt", t.panel_alt),
                ("editor_bg", t.editor_bg),
            ];
            for (sn, s) in surfaces {
                for (fname, fg) in [
                    ("text", t.text),
                    ("text_dim", t.text_dim),
                    ("accent", t.accent),
                    ("danger", t.danger),
                    ("warn", t.warn),
                    ("ok", t.ok),
                    ("line_number", t.line_number),
                ] {
                    let c = contrast(fg, s);
                    assert!(c >= 4.5, "{name}: {fname} on {sn} = {c:.2}");
                }
            }
            for (n, bg) in [("accent", t.accent), ("accent_hover", t.accent_hover)] {
                let c = contrast(t.on_accent, bg);
                assert!(c >= 4.5, "{name}: on_accent on {n} = {c:.2}");
            }
        }
    }

    #[test]
    fn apply_sets_visuals_and_tokens() {
        let ctx = Context::default();
        for c in [ThemeChoice::Dark, ThemeChoice::Light] {
            let t = Tokens::for_choice(c);
            apply(&ctx, &t);
            assert_eq!(ctx.style().visuals.dark_mode, t.dark);
            assert_eq!(tokens(&ctx), t);
        }
    }
}
