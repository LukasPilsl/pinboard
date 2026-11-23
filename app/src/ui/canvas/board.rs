//! Board drawing: artwork, header pins, level dots and pin labels.
use super::{pos, Palette};
use crate::emulator::Snapshot;
use crate::view::{self, Mm, PinHit, View};
use egui::{Align2, Color32, FontId, Pos2, Rect, Stroke, Vec2};
use pinboard_core::board::Board;
use pinboard_core::circuit::grid::PITCH_MM;

pub(super) fn header_name(board: &Board, i: usize) -> String {
    board
        .layout
        .as_ref()
        .and_then(|l| l.headers.get(i))
        .map(|h| h.name.clone())
        .unwrap_or_default()
}

pub(super) fn mm_rect(v: &View, min: Pos2, a: Mm, b: Mm) -> Rect {
    Rect::from_two_pos(pos(v.to_screen(a), min), pos(v.to_screen(b), min))
}

#[allow(clippy::too_many_arguments)]
pub(super) fn draw_board(
    p: &egui::Painter,
    v: &View,
    min: Pos2,
    clip: Rect,
    board: &Board,
    o: Mm,
    pal: &Palette,
    snap: &Snapshot,
) {
    let Some(l) = board.layout.as_ref() else {
        return;
    };
    let r = mm_rect(v, min, o, (o.0 + l.width_mm, o.1 + l.height_mm));
    if !r.intersects(clip) {
        return;
    }
    let art = super::super::board_art::draw(p, v, min, clip, board, o, pal.bg);
    if !art {
        p.rect_filled(r, 3.0 * v.scale, pal.board);
    }
    let pitch = v.pitch_px();
    let pins = view::board_pins(board, o);
    let half = pitch * 0.5;
    let center_y = o.1 + l.height_mm / 2.0;
    for hi in 0..l.headers.len() {
        let mine: Vec<&PinHit> = pins.iter().filter(|q| q.header == hi).collect();
        if mine.is_empty() {
            continue;
        }
        let (mut x0, mut y0, mut x1, mut y1) = (f64::MAX, f64::MAX, f64::MIN, f64::MIN);
        for q in &mine {
            x0 = x0.min(q.mm.0);
            y0 = y0.min(q.mm.1);
            x1 = x1.max(q.mm.0);
            y1 = y1.max(q.mm.1);
        }
        let m = PITCH_MM / 2.0;
        let hr = mm_rect(v, min, (x0 - m, y0 - m), (x1 + m, y1 + m));
        if !hr.intersects(clip) {
            continue;
        }
        if !art {
            p.rect_filled(hr, 0.0, pal.header);
        }
        for q in mine {
            let c = pos(v.to_screen(q.mm), min);
            if !clip.expand(40.0).contains(c) {
                continue;
            }
            if art {
                // The artwork already shows the pin: only mark the wire target.
                if pitch >= 6.0 {
                    p.circle_stroke(
                        c,
                        half * 0.55,
                        Stroke::new(1.0, pal.pad.gamma_multiply(0.7)),
                    );
                }
            } else {
                p.rect_filled(
                    Rect::from_center_size(c, Vec2::splat(half * 0.8)),
                    0.0,
                    pal.pad,
                );
            }
            if pitch >= 14.0 {
                let st = board
                    .pins
                    .iter()
                    .find(|b| b.name == q.name)
                    .and_then(|b| snap.pins.get(b.digital as usize));
                let over = snap.circuit_warnings.contains(&q.name);
                if let Some(st) = st {
                    pin_dot(p, c, half * 0.3, st, over);
                }
            }
            if (!art && pitch >= 12.0) || pitch >= 26.0 {
                let (anchor, off) = if q.mm.1 > center_y {
                    (Align2::CENTER_BOTTOM, -half * 1.1)
                } else {
                    (Align2::CENTER_TOP, half * 1.1)
                };
                let fs = (pitch * 0.32).clamp(8.0, 14.0);
                p.text(
                    Pos2::new(c.x, c.y + off),
                    anchor,
                    &q.name,
                    FontId::monospace(fs),
                    Color32::WHITE,
                );
            }
        }
    }
}

/// Level dot: filled = driven output (bright high / dim low), ring = input.
/// `over`: pin named in an overcurrent warning, drawn red and larger.
fn pin_dot(p: &egui::Painter, c: Pos2, r: f32, st: &crate::emulator::PinState, over: bool) {
    let (hi, lo) = (
        Color32::from_rgb(90, 255, 90),
        Color32::from_rgb(25, 80, 25),
    );
    let (col, r) = if over {
        (Color32::from_rgb(255, 40, 40), r * 1.4)
    } else if st.level {
        (hi, r)
    } else {
        (lo, r)
    };
    if st.driven.is_some() {
        p.circle_filled(c, r, col);
    } else {
        p.circle_stroke(c, r, Stroke::new(1.5, col));
    }
}
