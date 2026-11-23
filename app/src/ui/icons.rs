//! Tiny vector icons drawn with the egui painter (no font glyphs, no image assets), so they
//! look the same on every platform and follow the theme colours.
use super::theme::{self, ROUND_BTN};
use egui::{epaint::PathStroke, Color32, Painter, Pos2, Rect, Response, Sense, Stroke, Ui, Vec2};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Icon {
    Check,
    Arrow,
    Magnifier,
    Plot,
    Sketchbook,
    Examples,
    Boards,
    Sun,
    Moon,
    Close,
}

/// Draw `icon` inside the square `r`. `cut` is the surface colour (used by the moon crescent).
pub fn paint(p: &Painter, r: Rect, icon: Icon, color: Color32, cut: Color32) {
    let at = |x: f32, y: f32| Pos2::new(r.min.x + x * r.width(), r.min.y + y * r.height());
    let s = Stroke::new(1.8, color);
    let line = |pts: &[(f32, f32)]| {
        let v: Vec<Pos2> = pts.iter().map(|&(x, y)| at(x, y)).collect();
        p.add(egui::Shape::line(v, PathStroke::new(s.width, s.color)));
    };
    let rad = r.width();
    match icon {
        Icon::Check => line(&[(0.24, 0.52), (0.42, 0.70), (0.77, 0.31)]),
        Icon::Arrow => {
            line(&[(0.22, 0.5), (0.78, 0.5)]);
            line(&[(0.55, 0.26), (0.79, 0.5), (0.55, 0.74)]);
        }
        Icon::Magnifier => {
            p.circle_stroke(at(0.43, 0.43), 0.2 * rad, s);
            line(&[(0.58, 0.58), (0.8, 0.8)]);
        }
        Icon::Plot => line(&[(0.14, 0.68), (0.36, 0.4), (0.55, 0.6), (0.86, 0.24)]),
        Icon::Sketchbook => {
            p.rect_stroke(Rect::from_two_pos(at(0.22, 0.18), at(0.78, 0.82)), 2.0, s);
            line(&[(0.36, 0.18), (0.36, 0.82)]);
            line(&[(0.5, 0.38), (0.66, 0.38)]);
            line(&[(0.5, 0.54), (0.66, 0.54)]);
        }
        Icon::Examples => {
            for (x, y) in [(0.2, 0.2), (0.54, 0.2), (0.2, 0.54), (0.54, 0.54)] {
                p.rect_stroke(Rect::from_two_pos(at(x, y), at(x + 0.26, y + 0.26)), 1.5, s);
            }
        }
        Icon::Boards => {
            p.rect_stroke(Rect::from_two_pos(at(0.3, 0.3), at(0.7, 0.7)), 2.0, s);
            for k in [0.4, 0.6] {
                line(&[(k, 0.14), (k, 0.3)]);
                line(&[(k, 0.7), (k, 0.86)]);
                line(&[(0.14, k), (0.3, k)]);
                line(&[(0.7, k), (0.86, k)]);
            }
        }
        Icon::Sun => {
            p.circle_stroke(at(0.5, 0.5), 0.15 * rad, s);
            for i in 0..8 {
                let a = i as f32 * std::f32::consts::FRAC_PI_4;
                let (sn, cs) = a.sin_cos();
                line(&[
                    (0.5 + 0.26 * cs, 0.5 + 0.26 * sn),
                    (0.5 + 0.36 * cs, 0.5 + 0.36 * sn),
                ]);
            }
        }
        Icon::Close => {
            line(&[(0.28, 0.28), (0.72, 0.72)]);
            line(&[(0.72, 0.28), (0.28, 0.72)]);
        }
        Icon::Moon => {
            p.circle_filled(at(0.46, 0.5), 0.3 * rad, color);
            p.circle_filled(at(0.62, 0.4), 0.26 * rad, cut);
        }
    }
}

/// Flat square icon button (rail, toolbar toggles). `selected` shows the accent indicator.
pub fn flat_button(ui: &mut Ui, icon: Icon, tip: &str, selected: bool, enabled: bool) -> Response {
    let t = theme::tokens(ui.ctx());
    let size = Vec2::splat(34.0);
    let (rect, resp) = ui.allocate_exact_size(size, Sense::click());
    let hovered = resp.hovered() && enabled;
    let bg = if selected || hovered {
        t.panel_alt
    } else {
        Color32::TRANSPARENT
    };
    if ui.is_rect_visible(rect) {
        ui.painter().rect_filled(rect, 6.0, bg);
        let col = if !enabled {
            t.text_dim.gamma_multiply(0.5)
        } else if selected {
            t.accent
        } else {
            t.text
        };
        paint(
            ui.painter(),
            Rect::from_center_size(rect.center(), Vec2::splat(20.0)),
            icon,
            col,
            bg,
        );
        if selected {
            let bar = Rect::from_min_size(rect.min, Vec2::new(2.0, rect.height()));
            ui.painter().rect_filled(bar, 0.0, t.accent);
        }
    }
    resp.on_hover_text(tip)
}

/// Round teal button with an icon (Verify, Upload).
pub fn round_button(ui: &mut Ui, icon: Icon, tip: &str, enabled: bool) -> Response {
    let t = theme::tokens(ui.ctx());
    let (rect, resp) = ui.allocate_exact_size(Vec2::splat(ROUND_BTN), Sense::click());
    let fill = if !enabled {
        t.panel_alt
    } else if resp.hovered() {
        t.accent_hover
    } else {
        t.accent
    };
    if ui.is_rect_visible(rect) {
        ui.painter()
            .circle_filled(rect.center(), ROUND_BTN / 2.0, fill);
        let fg = if enabled { t.on_accent } else { t.text_dim };
        paint(
            ui.painter(),
            Rect::from_center_size(rect.center(), Vec2::splat(18.0)),
            icon,
            fg,
            fill,
        );
    }
    resp.on_hover_text(tip)
}
